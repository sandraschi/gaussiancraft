//! Prompt helpers for World Labs: `expand` turns a short idea into a prompt for
//! a 3D world, `refine` improves a prompt that is already there.
//!
//! Both ask the LLM chosen in Settings > LLM, and only when it runs on this
//! computer: a helper must not cost money or send the text away. Nothing goes
//! to World Labs and nothing is saved; the caller decides what to do with the text.

use craft_ai_core::chat::{chat, is_local, Cancel, ChatMessage, ChatReply, ChatRequest};
use craft_ai_core::CraftAiConfig;
use serde_json::{json, Value};
use splat_worlds::MAX_PROMPT_CHARS;

use crate::error::{Error, Result};
use crate::llm::ai;
use crate::paths::str_arg;

/// The first one is the default.
pub const STYLES: &[&str] = &["cinematic", "stylized", "realism", "fantasy", "sci-fi"];
const MAX_TOKENS: u32 = 900;

const RULES: &str = "\
You write prompts for a generator that builds a 3D world people can walk through. \
Describe only what can be built and seen: the space and its layout, sizes in metres, \
materials and wear, light and time of day, weather, how densely objects stand, the ground, \
what is overhead, and what closes the view at the edges (mist, a wall, distant hills). \
Turn a mood into things that can be seen. Leave out painting techniques, camera terms, \
quality keywords such as 8k, stories, and recognisable people. \
Write one paragraph of 100 to 200 words in plain sentences. \
Answer with the prompt text only: no introduction, headings, lists or markdown.";

#[derive(Clone, Copy)]
pub(crate) enum Helper {
    Expand,
    Refine,
}

impl Helper {
    /// The argument that holds the user's text.
    fn text_key(self) -> &'static str {
        match self {
            Helper::Expand => "idea",
            Helper::Refine => "prompt",
        }
    }

    fn task(self) -> &'static str {
        match self {
            Helper::Expand => {
                "The user gives a short idea. Expand it into a full prompt and invent \
                 fitting details."
            }
            Helper::Refine => {
                "The user gives a finished prompt. Improve it: keep every place, object, colour \
                 and size it names, replace what cannot be built, and add only what is missing."
            }
        }
    }
}

struct Answer {
    text: String,
    cut_off: bool,
}

pub(crate) fn run(helper: Helper, args: &Value) -> Result<Value> {
    let cfg = CraftAiConfig::load();
    help(&cfg, helper, args, |req| {
        let out = chat(&cfg, req, &Cancel::default()).map_err(ai)?;
        let cut_off = out
            .completion_tokens
            .is_some_and(|n| n >= u64::from(req.max_tokens));
        match out.reply {
            ChatReply::Text(text) => Ok(Answer { text, cut_off }),
            ChatReply::ToolCalls { .. } => Err(Error::Api(
                "the model answered with a tool call, not text".into(),
            )),
        }
    })
}

fn help(
    cfg: &CraftAiConfig,
    helper: Helper,
    args: &Value,
    ask: impl FnOnce(&ChatRequest) -> Result<Answer>,
) -> Result<Value> {
    let text = str_arg(args, helper.text_key())?.trim();
    if text.is_empty() {
        return Err(Error::Invalid(format!(
            "'{}' must not be empty",
            helper.text_key()
        )));
    }
    let style = match args.get("style") {
        None | Some(Value::Null) => STYLES[0],
        Some(v) => STYLES
            .iter()
            .copied()
            .find(|s| v.as_str() == Some(*s))
            .ok_or_else(|| {
                Error::Invalid(format!("unknown style {v} (known: {})", STYLES.join(", ")))
            })?,
    };
    check_local(cfg)?;
    let req = ChatRequest {
        messages: vec![
            ChatMessage::system(format!("{RULES}\n\n{}\nStyle: {style}.", helper.task())),
            ChatMessage::user(text),
        ],
        tools: Vec::new(),
        max_tokens: MAX_TOKENS,
        num_ctx: Some(8192),
    };
    let start = std::time::Instant::now();
    let answer = ask(&req)?;
    if answer.cut_off {
        return Err(Error::Api(
            "the model wrote too much and was cut off; try again or choose another model".into(),
        ));
    }
    let prompt = tidy(&answer.text);
    if prompt.is_empty() {
        return Err(Error::Api("the model answered without a prompt".into()));
    }
    let chars = prompt.chars().count();
    if chars > MAX_PROMPT_CHARS {
        return Err(Error::Api(format!(
            "the model wrote {chars} characters; World Labs takes at most {MAX_PROMPT_CHARS}. \
             Try again or choose another model"
        )));
    }
    Ok(json!({
        "success": true,
        "original": text,
        "prompt": prompt,
        "style": style,
        "chars": chars,
        "provider": cfg.provider,
        "model": cfg.model,
        "ms": u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX),
        "note": "written by the local model; nothing was saved or sent to World Labs",
    }))
}

/// Ollama also lists models that run on its servers (`name:cloud`,
/// `name:120b-cloud`); those are neither free nor private.
fn check_local(cfg: &CraftAiConfig) -> Result<()> {
    let model = cfg.model.trim();
    if model.is_empty() {
        return Err(Error::Invalid(
            "no LLM is chosen; pick a local model in Settings > LLM".into(),
        ));
    }
    let hosted = model
        .rsplit_once(':')
        .is_some_and(|(_, tag)| tag == "cloud" || tag.ends_with("-cloud"));
    if hosted || !is_local(cfg) {
        return Err(Error::Unsupported(format!(
            "the prompt helpers only use a model on this computer, and '{model}' ({}) is a cloud \
             model; pick an Ollama or LM Studio model in Settings > LLM",
            cfg.provider
        )));
    }
    Ok(())
}

/// One plain paragraph: no code fence, bold marks or typographic punctuation.
fn tidy(reply: &str) -> String {
    let mut out = String::with_capacity(reply.len());
    for c in reply
        .lines()
        .filter(|l| !l.trim_start().starts_with("```"))
        .flat_map(|l| l.chars().chain(std::iter::once(' ')))
    {
        match c {
            '\u{2010}'..='\u{2015}' => out.push('-'),
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201C}' | '\u{201D}' => out.push('"'),
            '\u{2026}' => out.push_str("..."),
            '\u{FFFD}' => out.push('-'),
            c => out.push(c),
        }
    }
    let out = out.replace("**", "");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use std::cell::RefCell;

    fn local() -> CraftAiConfig {
        CraftAiConfig {
            provider: "ollama".into(),
            model: "gemma4:12b".into(),
            ..Default::default()
        }
    }

    fn answer(text: &str) -> Result<Answer> {
        Ok(Answer {
            text: text.into(),
            cut_off: false,
        })
    }

    #[test]
    fn the_idea_and_style_reach_the_model_and_its_text_comes_back() {
        let seen = RefCell::new(String::new());
        let v = help(
            &local(),
            Helper::Expand,
            &json!({"idea": "misty garden", "style": "fantasy"}),
            |req| {
                *seen.borrow_mut() = format!("{:?}", req.messages);
                answer("A walled garden, 20 metres wide.")
            },
        )
        .unwrap();
        assert!(seen.borrow().contains("misty garden") && seen.borrow().contains("fantasy"));
        assert_eq!(v["prompt"], "A walled garden, 20 metres wide.");
        assert_eq!(v["original"], "misty garden");
    }

    #[test]
    fn nothing_is_sent_to_a_model_that_is_not_on_this_computer() {
        for (provider, model, endpoint) in [
            ("openai", "gpt-x", ""),
            ("anthropic", "claude-x", ""),
            ("custom", "m", "https://llm.example.com"),
            ("ollama", "deepseek-v4-flash:cloud", ""),
            ("ollama", "gpt-oss:120b-cloud", ""),
            ("ollama", "", ""),
        ] {
            let cfg = CraftAiConfig {
                provider: provider.into(),
                model: model.into(),
                custom_endpoint: endpoint.into(),
                ..Default::default()
            };
            let asked = RefCell::new(false);
            let r = help(&cfg, Helper::Refine, &json!({"prompt": "a cave"}), |_| {
                *asked.borrow_mut() = true;
                answer("x")
            });
            assert!(r.is_err(), "{provider}/{model}");
            assert!(!*asked.borrow(), "{provider}/{model} was asked");
        }
    }

    #[test]
    fn wrapping_and_typographic_characters_are_removed() {
        let v = help(&local(), Helper::Expand, &json!({"idea": "cave"}), |_| {
            answer("```text\n**A cave** \u{2014} 5\u{2013}8 metres high,\n\nthe \u{201c}Caf\u{e9}\u{201d} sign isn\u{2019}t lit.\n```")
        })
        .unwrap();
        assert_eq!(
            v["prompt"],
            "A cave - 5-8 metres high, the \"Caf\u{e9}\" sign isn't lit."
        );
    }

    #[test]
    fn a_reply_world_labs_could_not_use_is_an_error() {
        let ask = |a: Answer| {
            help(
                &local(),
                Helper::Expand,
                &json!({"idea": "cave"}),
                move |_| Ok(a),
            )
            .unwrap_err()
            .error_type()
        };
        let reply = |text: String, cut_off| Answer { text, cut_off };
        assert_eq!(ask(reply("half a sent".into(), true)), "api");
        assert_eq!(ask(reply("```\n```".into(), false)), "api");
        let long = "x".repeat(splat_worlds::MAX_PROMPT_CHARS + 1);
        assert_eq!(ask(reply(long, false)), "api");
    }

    #[test]
    fn bad_arguments_are_refused_before_the_model_is_asked() {
        for args in [
            json!({}),
            json!({"idea": "  "}),
            json!({"idea": "cave", "style": "cubist"}),
            json!({"idea": "cave", "style": 7}),
        ] {
            let e = help(&local(), Helper::Expand, &args, |_| answer("asked")).unwrap_err();
            assert_eq!(e.error_type(), "invalid", "{args}");
        }
    }
}
