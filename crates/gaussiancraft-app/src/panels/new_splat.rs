//! `File > New Splat...`: the ways to make a splat, side by side. On this
//! computer with separate programs, or by World Labs for paid credits.

use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewSplatChoice {
    None,
    Close,
    DiyTrainVideoOrPhotos { use_glomap: bool },
    DiySharpPhoto,
    WorldLabs { kind: &'static str },
    OpenSettingsWorldLabs,
    OpenSettingsEngines,
}

pub fn show(ctx: &egui::Context) -> NewSplatChoice {
    let mut open = true;
    let mut choice = NewSplatChoice::None;
    egui::Window::new("New splat")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(560.0)
        .show(ctx, |ui| {
            ui.label("GaussianCraft does not contain a trainer. It runs separate programs that you install, or sends the job to World Labs.");
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                // Track 1: Pure DIY (Free, Local)
                cols[0].group(|ui| {
                    ui.label(egui::RichText::new("On this computer (free)").strong());
                    ui.small("Needs a good graphics card. Nothing leaves this computer.");
                    ui.add_space(6.0);
                    if ui.button("From video or photos").clicked() {
                        choice = NewSplatChoice::DiyTrainVideoOrPhotos { use_glomap: false };
                    }
                    ui.small("Walk around the thing while filming. Needs FFmpeg, COLMAP and Brush.");
                    ui.add_space(4.0);
                    if ui.button("From video or photos, faster camera search").clicked() {
                        choice = NewSplatChoice::DiyTrainVideoOrPhotos { use_glomap: true };
                    }
                    ui.small("The same with GLOMAP to find the camera positions.");
                    ui.add_space(4.0);
                    if ui.button("From one photo").clicked() {
                        choice = NewSplatChoice::DiySharpPhoto;
                    }
                    ui.small("Needs ml-sharp by Apple (its own licence). Good for small camera moves only.");
                    ui.add_space(6.0);
                    if ui.small_button("Which programs are here?").clicked() {
                        choice = NewSplatChoice::OpenSettingsEngines;
                    }
                });

                // Track 2: World Labs Marble (Cloud)
                cols[1].group(|ui| {
                    ui.label(egui::RichText::new("World Labs (online, paid)").strong());
                    ui.small("Your text or pictures go to World Labs, and a world costs credits. It is planned first; nothing is spent before you confirm.");
                    ui.add_space(6.0);
                    if ui.button("From text").clicked() {
                        choice = NewSplatChoice::WorldLabs { kind: "text" };
                    }
                    if ui.button("From one picture or panorama").clicked() {
                        choice = NewSplatChoice::WorldLabs { kind: "image" };
                    }
                    if ui.button("From several pictures").clicked() {
                        choice = NewSplatChoice::WorldLabs {
                            kind: "multi-image",
                        };
                    }
                    if ui.button("From a video").clicked() {
                        choice = NewSplatChoice::WorldLabs { kind: "video" };
                    }
                    ui.add_space(6.0);
                    if ui.small_button("Key and credits...").clicked() {
                        choice = NewSplatChoice::OpenSettingsWorldLabs;
                    }
                });
            });
            ui.add_space(8.0);
            if ui.button("Close").clicked() {
                choice = NewSplatChoice::Close;
            }
        });
    if !open && choice == NewSplatChoice::None {
        choice = NewSplatChoice::Close;
    }
    choice
}
