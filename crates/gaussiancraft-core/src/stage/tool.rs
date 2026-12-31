//! The stage as agents see it: the `splat_stage` tool.

use serde_json::{json, Value};

pub fn tool() -> Value {
    let mut properties = json!({
            "action": {"type": "string", "enum": crate::stage::ACTIONS, "default": "get"},
            "input": {"type": "string", "description": "The splat file (all actions but list and kinds)"},
            "id": {"type": "string"},
            "kind": {"type": "string", "enum": ["picture", "screen", "figure", "portal", "sound", "note"]},
            "name": {"type": "string"},
            "position": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Middle of a picture, screen or sound; foot of a figure, portal or note"},
            "turn_deg": {"type": "number", "description": "Around the vertical; at 0 the front looks towards the viewer at yaw 0"},
            "tilt_deg": {"type": "number"},
            "size": {"type": "number", "description": "Height"},
            "file": {"type": "string", "description": "Picture, video, sound or .glb model; for import the .json file"},
            "target": {"type": "string", "description": "Portal: the splat file it leads to"},
            "text": {"type": "string", "description": "Note, message, or caption of a saved view"},
            "motion": {"type": "string", "description": "Figure: name of a movement in the .glb"},
            "radius": {"type": "number", "description": "How near one has to come: sound heard, note shown, portal entered"},
            "volume": {"type": "number", "minimum": 0, "maximum": 1},
            "looped": {"type": "boolean"},
            "paused": {"type": "boolean"},
            "speak": {"type": "boolean", "description": "Read the text aloud (offline, eSpeak NG)"},
            "face_viewer": {"type": "boolean"},
            "hidden": {"type": "boolean"}
    });
    let more = json!({
            "yaw_deg": {"type": "number"},
            "pitch_deg": {"type": "number"},
            "fov_deg": {"type": "number"},
            "distance_scale": {"type": "number"},
            "pan": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
            "seconds": {"type": "number", "description": "How long the tour stays at a view"},
            "travel_seconds": {"type": "number", "description": "How long it takes to get to the view"},
            "sky": {"type": ["object", "null"], "description": "Colours are [r, g, b] in 0..1; a panorama is a 2:1 picture"},
            "weather": {"type": ["string", "null"], "enum": ["snow", "rain", "embers", "fireflies", "dust", null]},
            "light": {"type": ["array", "null"], "items": {"type": "number"}, "description": "[r, g, b] in 0..1; [1,1,1] changes nothing"},
            "ambience": {"type": ["object", "null"]},
            "scale": {"type": "number", "description": "File units per metre; sizes of new things follow it"},
            "eye_height": {"type": "number"},
            "floor": {"type": ["number", "null"], "description": "Height of a flat floor where there is no collider"},
            "collider": {"type": ["string", "null"], "description": ".glb to walk on; default is the one beside the splat"},
            "voice": {"type": "string", "description": "eSpeak NG voice, e.g. en or de"},
            "at": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
            "width": {"type": "integer", "minimum": 16, "maximum": 4096, "default": 1280},
            "height": {"type": "integer", "minimum": 16, "maximum": 4096, "default": 720},
            "fps": {"type": "integer", "minimum": 1, "maximum": 60, "default": 30},
            "output": {"type": "string", "description": "film: .mp4; export: .json"},
            "overwrite": {"type": "boolean", "default": false}
    });
    if let (Value::Object(all), Value::Object(more)) = (&mut properties, more) {
        all.extend(more);
    }
    json!({
        "name": "splat_stage",
        "description": "Things placed in a world besides its splats; the splat file itself never changes, and an open GaussianCraft window shows each change within a second. action: get (default), list (worlds with a stage), kinds (what can be placed, weathers, whether ffmpeg and eSpeak NG are there), add (kind picture|screen|figure|portal|sound|note, position), update (id, changed keys; null clears one), remove (id), clear (all), undo, set (sky {top, bottom} or {panorama, turn_deg}, weather, light, ambience {file, volume}, scale, eye_height, floor, collider, voice), say (a message to whoever has the world open; speak reads it aloud), view_save / view_remove (saved views; in order they are the tour), pick (world position at pixel at=[x,y] of a splat_render picture made with the same view and size: use it to find positions), film (the tour as .mp4 with background sound and read-aloud texts; one full turn when no views are saved; takes minutes), export / import (.json). Positions are in the splat file's units, y up. To look at the result, use splat_render with stage=true.",
        "inputSchema": {"type": "object", "properties": properties}
    })
}
