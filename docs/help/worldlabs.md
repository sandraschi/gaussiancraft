# World Labs credits and costs

World Labs Marble turns a prompt, images or a short video into a world. It needs a World
Labs account with **API credits** (bought on platform.worldlabs.ai; web-app credits do not
work for the API).

## Your key

Enter it in Settings > World Labs. It is stored in the operating system's credential store
and never shown again; GaussianCraft only says whether a key is set. `WORLDLABS_API_KEY` in the
environment wins over the stored key.

## Spend guard

- **Every generation is a dry run** until you confirm it. The dry run shows exactly what
  would be sent and what it costs.
- A **spend cap** (default 4500 credits, Settings > World Labs) stops confirmed submissions
  once GaussianCraft's own ledger reaches it.
- Every confirmed submission is written to the spend ledger (`marble-ledger.jsonl` in the
  data folder). Check account shows the live balance next to the ledger.

## Help with the prompt

In the Worlds panel choose `generate`, type a few words and press **Expand idea**: a local model
writes a full description of the place. **Refine prompt** improves a prompt you already have and
keeps what it names. **Undo prompt change** brings the old text back. Read the result before you
generate; a small model can invent things you did not want.

The helpers use the model from Settings > LLM and only one that runs on this computer (Ollama or
LM Studio). They cost nothing, save nothing and send nothing to World Labs. A cloud model is refused.

For agents and the command line: `splat_prompts` or `gaussiancraft-cli prompts` with the actions
`expand` (`idea`) and `refine` (`prompt`), and an optional `style`: cinematic, stylized, realism,
fantasy, sci-fi.

## Sources for prompts

- **Paintings**: a folder with one subfolder per artist; the prompt always names the
  painting and the artist.
- **Plex**: browse your Plex server, cut a clip of up to 60 seconds, generate from the clip.
  Needs your Plex token (`gaussiancraft-cli secret set plex`).
- **Gallery**: browse and fetch public community worlds without spending anything.
