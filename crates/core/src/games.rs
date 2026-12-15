//! Harry's games. A new game is one row: the name shown in logs and its process file name.
//! Cleaners skip these; profiles (step 28) switch on them.

pub struct Game {
    pub name: &'static str,
    pub exe: &'static str,
}

pub const GAMES: &[Game] = &[
    Game { name: "Roblox", exe: "RobloxPlayerBeta.exe" },
    Game { name: "Fortnite", exe: "FortniteClient-Win64-Shipping.exe" },
    Game { name: "Geometry Dash", exe: "GeometryDash.exe" },
    Game { name: "Stardew Valley", exe: "Stardew Valley.exe" },
    Game { name: "Stardew Valley (SMAPI)", exe: "StardewModdingAPI.exe" },
];
