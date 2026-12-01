// SPDX-License-Identifier: GPL-3.0-or-later
//! The mod layer: profiles, registry, manager and the overlay API. No dependency on the game, sim,
//! platform or formats crates: the `game` crate is the only bridge — it builds the [`WorldSnapshot`]
//! and hands the two hooks (input, post-frame draw) in.
//!
//! The owner's requirements (docs/mods-design.md): vanilla is the default and a tested guarantee; a
//! disabled mod costs nothing; the whole layer compiles out behind a Cargo feature in the `game` crate;
//! overlays read an immutable snapshot through a draw-only context; settings are per-profile sidecar
//! files in the user's config folder.

mod bottomhud;
mod economy;
mod eventlog;
mod manager;
mod manager_screen;
mod hotkeyhelp;
pub mod layout;
mod minimap;
mod overlay;
mod palette;
pub mod profile;
mod registry;
mod streetcam;
mod streetzoom;
mod unitinfo;
mod savebackup;

pub use bottomhud::{order_origin as hud_order_origin, portrait_origin as hud_portrait_origin, HEIGHT as HUD_HEIGHT};
pub use manager::{take_request, Manager};
pub use overlay::{
    gang_of, is_selected, ActorSnapshot, BusinessSnapshot, DrawContext, EconomySnapshot, EventLine, HostEvent, Hotkey, InputEvent, InputResult, Mod, PanelCorner,
    PanelRect, PanelSpec, PlanCam, Request, Settings,
    StreetCam, TileClass, TileGrid, ViewKind, WorldSnapshot, SELECTION_BITS,
};
pub use palette::{commands, Command, Palette, KEY as PALETTE_KEY};
pub use profile::{config_dir, profiles_dir, ModEntry, Profile, CUSTOM, VANILLA};
pub use registry::{builtin, ModConstructor, ModInfo, Registry, SettingSpec};

/// Major version of the public third-party mod API described in `docs/mods-api.md`.
/// Breaking API changes require incrementing this value and documenting a migration path.
pub const MOD_API_VERSION: u16 = 3;

/// The built-in registry (see [`registry::builtin`]): the minimap, unit info, economy overview, street zoom,
/// command palette, bottom HUD and the optional help / save tools.
pub fn default_registry() -> Registry {
    registry::builtin()
}

/// An empty, immutable snapshot (used by the manager contract tests, which never need a real world).
pub fn empty_snapshot() -> WorldSnapshot {
    WorldSnapshot::default()
}
