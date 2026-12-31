# GaussianCraft User Guide

Welcome to GaussianCraft (formerly SplatCraft), a pure-Rust desktop viewer, editor, converter and headless GPU renderer for 3D Gaussian splats (`PLY`, `SPZ v2/v3/v4`, `SPLAT`). Open splats locally, crop and prune floaters, merge scenes, render stills or turntables, plan local training runs (`ffmpeg` -> `COLMAP` -> `Brush`), or generate scenes through World Labs Marble behind a hard spend cap.

![GaussianCraft window showing the built-in lighthouse sample scene](../images/sample.png)

## Start here

1. [Getting started](getting-started.md): install GaussianCraft, open the built-in lighthouse sample scene, navigate the 3D viewport and inspect your first splat.
2. [Formats, editing and rendering](formats-editing-and-rendering.md): PLY/SPZ/SPLAT conversion, the ordered edit pipeline (`crop`, `prune`, `opacity`, `color`, `transform`, `reduce_sh`), merging 2-64 scenes, headless GPU stills/turntables and collider/surface meshes.

## Making new splats

3. [DIY training pipeline and TRELLIS.2](training-and-trellis.md): checking external tools (`engines`), planning and supervising local video-to-splat training (`ffmpeg`, `COLMAP`, `Brush`) and TRELLIS.2 object-to-GLB jobs.
4. [World Labs Marble and spend guards](worldlabs-and-safety.md): dry-run generation, `confirm_spend`, `marble-ledger.jsonl`, `GAUSSIANCRAFT_MARBLE_CAP`, Windows Credential Manager secrets and path confinement.

## Automation and help

5. [Working headless, CLI, MCP and shortcuts](working-headless-and-troubleshooting.md): `gaussiancraft-cli` subcommands, folder-locked MCP server, troubleshooting and viewport controls.

## About this guide

- Inside the app, press `F1` or choose **Help -> Help Topics** to browse the 11 in-app help pages under [docs/help/](../help/).
- The same chapters in `docs/guide/` also build the offline PDF and EPUB 3 Owner's Manual in `docs/booklet/`.
