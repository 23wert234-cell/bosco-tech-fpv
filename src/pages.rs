//! The menu: its tabs, what is in them, every setting with its place, name and
//! help, and where all that is on the screen. The main loop has the values and
//! does what is picked; the page of a phone (web/touch.js) gets the same rows.
use super::*;
use crate::editor::shelf;

pub const HOME: usize = 0;
pub const SOLO: usize = 1;
pub const ONLINE: usize = 2;
pub const DRONE: usize = 3;
pub const CREATE: usize = 4;
pub const OPTIONS: usize = 5;
pub const TABS: [&str; 6] = ["HOME", "SOLO", "MULTIPLAYER", "DRONE", "CREATE", "OPTIONS"];

// ---- the pages behind the entries ----
// Numbers of `menu_sub`; the ones without a name here are older than this file.

pub const MAPS: usize = 1;
pub const COURSES: usize = 2;
pub const NEWS: usize = 3;
pub const GHOSTS: usize = 4;
pub const TRACK: usize = 5;
pub const KEYS: usize = 6;
pub const PICTURE: usize = 7;
pub const SOUND: usize = 8;
pub const CONTROLS: usize = 9;
pub const GARAGE: usize = 10;
pub const SCREEN: usize = 11;
pub const WORLD: usize = 12;
pub const BUTTONS: usize = 13;
pub const OSD: usize = 14;
pub const DOGFIGHT: usize = 15;
pub const CAMERA: usize = minigames::MENU + 1;
pub const FLIGHT: usize = minigames::MENU + 2;
pub const CLIPS: usize = minigames::MENU + 3;
/// SOLO > KAMIKAZE FRONT
pub const FRONT: usize = minigames::MENU + 4;

/// The groups of OPTIONS.
pub fn options(sub: usize) -> bool {
    matches!(sub, PICTURE | SOUND | CONTROLS | SCREEN | WORLD | CAMERA | FLIGHT | CLIPS)
}

pub struct Entry {
    pub name: &'static str,
    /// 0: something begins at once
    pub page: usize,
    pub help: &'static str,
}

const fn entry(name: &'static str, page: usize, help: &'static str) -> Entry {
    Entry { name, page, help }
}

const ENTRIES: [&[Entry]; 6] = [
    &[
        entry("QUICK RACE", 0, "Straight into a race on the map and course you raced last."),
        entry("TRAINING", 0, "Learn to fly, step by step, on a quiet map."),
        entry("WHAT'S NEW", NEWS, "What changed in the latest versions of the game."),
        entry("UPDATE", update_page::MENU, "Looks for a new version and gets it."),
        entry("QUIT", 0, "Closes the game."),
    ],
    &[
        entry("FREESTYLE", MAPS, "Fly freely on any map: no gates, no clock, points for tricks."),
        entry("PLACE TO START", MAPS, "Pick a map, then the place on it where your flights begin."),
        entry("RACE", MAPS, "Pick a map and a course, and race against the clock."),
        entry("RANDOM RACE", 0, "A race on a map and a course that the game picks."),
        entry("RANKED", 0, "Race against your own best run on this course. It flies along as a ghost."),
        entry("GHOSTS", GHOSTS, "Your best runs. Pick one to race against it."),
        entry("DOGFIGHT", DOGFIGHT, "Guns against bots, offline."),
        entry("KAMIKAZE FRONT", FRONT, "Two sides and a line between them: push it with FPV drones, with and against bots."),
        entry("MINI GAMES", minigames::MENU, "Ribbons, ball, goats, drifting cars and motocross, against bots."),
        entry("CUSTOM GAMES", shelf::MAPS, "Fly on maps that you or others have made."),
    ],
    &[
        entry("RACING SERVER", 0, "Races against other pilots. Everybody starts at the same moment."),
        entry("FREESTYLE SERVER", 0, "Fly freely together with other pilots."),
        entry("KAMIKAZE: FRONT", 0, "Two sides and a line between them: jammers, fibre, nets, convoys."),
        entry("KAMIKAZE: CLASSIC", 0, "Everybody against everybody: blow up vehicles, and each other."),
        entry("DOGFIGHT SERVER", 0, "Guns against other pilots and bots."),
        entry("MINI GAMES SERVER", 0, "The mini games with other pilots."),
        entry("LEAVE SERVER", 0, "Ends the connection. You go on flying alone."),
        entry("PILOT NAME", 0, "What the other pilots see above your drone."),
        entry("SERVER ADDRESS", 0, "Host and port of the server. Leave it empty for the usual one."),
    ],
    &[
        entry("GARAGE", GARAGE, "Your aircraft, its parts and its colours."),
        entry("DOGFIGHT LOADOUT", loadout::DOGFIGHT, "Gun, tracers and, if you like, an aircraft of its own for dogfights."),
        entry("KAMIKAZE LOADOUT", loadout::KAMIKAZE, "If you like, an aircraft of its own for Kamikaze."),
    ],
    &[
        entry("MAP EDITOR", shelf::MAPS, "Build maps of your own, with gates and rules, and share them."),
        entry("TRACK EDITOR", TRACK, "Choose the gates of a quick track and fly it."),
    ],
    &[
        entry("PICTURE", PICTURE, "How the game looks, and how fast it runs."),
        entry("CAMERA & GOGGLES", CAMERA, "What the pilot's camera and goggles do to the picture."),
        entry("SOUND", SOUND, "How loud everything is, and the voices of the cockpit."),
        entry("CONTROLS", CONTROLS, "How the sticks feel, keys and controller buttons."),
        entry("SCREEN & TEXT", SCREEN, "How large texts are, and what is shown in flight."),
        entry("FLIGHT & CRASHES", FLIGHT, "Where flights begin, and what a crash does."),
        entry("WORLD", WORLD, "Wind, time of day and explosions."),
        entry("CLIPS & UPDATES", CLIPS, "Saving the last seconds as a clip, and looking for new versions."),
    ],
];

/// What a tab has. A page is always the newest version, closing it is up to
/// the player, and where nobody is connected there is nothing to leave.
pub fn entries(tab: usize, connected: bool) -> Vec<&'static Entry> {
    let web = cfg!(target_arch = "wasm32");
    ENTRIES[tab].iter().filter(|e| !(web && matches!(e.name, "UPDATE" | "QUIT")) && (connected || e.name != "LEAVE SERVER")).collect()
}

/// The game a server entry of MULTIPLAYER is for.
pub fn mode_of(name: &str) -> u8 {
    match name {
        "FREESTYLE SERVER" => 1,
        "KAMIKAZE: CLASSIC" => 2,
        "DOGFIGHT SERVER" => 3,
        "MINI GAMES SERVER" => net::proto::MINI,
        "KAMIKAZE: FRONT" => net::proto::FRONT,
        _ => 0,
    }
}

/// The row of an entry.
pub fn find(tab: usize, connected: bool, name: &str) -> usize {
    entries(tab, connected).iter().position(|e| e.name == name).unwrap_or(0)
}

/// The entry a page belongs to. Three have the list of the maps: `free` and
/// `pick` say which it is.
pub fn owner(tab: usize, sub: usize, free: bool, pick: bool) -> &'static str {
    let page = match sub {
        MAPS | COURSES => return if pick { "PLACE TO START" } else if free { "FREESTYLE" } else { "RACE" },
        KEYS | BUTTONS => CONTROLS,
        OSD => SCREEN,
        // opened from the dogfight's own page
        loadout::DOGFIGHT if tab == SOLO => DOGFIGHT,
        p if shelf::is_page(p) => shelf::MAPS,
        p if p == minigames::MENU && tab == ONLINE => return "MINI GAMES SERVER",
        p => p,
    };
    ENTRIES[tab].iter().find(|e| e.page == page && page != 0).map_or("", |e| e.name)
}

/// The tab of a page, for the hook `BOSCO_MENUSUB`. `BOSCO_TAB` has the numbers
/// the tabs had before DRONE came between them; that one is 5.
pub fn hook(tab: usize, sub: usize) -> (usize, usize) {
    let tab = match tab {
        3 => CREATE,
        4 => OPTIONS,
        5 => DRONE,
        t => t.min(ONLINE),
    };
    match sub {
        0 => (tab, 0),
        // their rows are in three groups now
        boom::MENU => (OPTIONS, WORLD),
        loadout::MENU => (DRONE, 0),
        GARAGE | loadout::DOGFIGHT | loadout::KAMIKAZE => (DRONE, sub),
        s if options(s) || matches!(s, KEYS | BUTTONS | OSD) => (OPTIONS, s),
        NEWS | update_page::MENU => (HOME, sub),
        TRACK => (CREATE, TRACK),
        MAPS | COURSES | GHOSTS | DOGFIGHT | FRONT => (SOLO, sub),
        s if s <= CLIPS => (tab, s),
        _ => (tab, 0),
    }
}

// ---- the settings ----

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Set {
    Preset,
    Lighting,
    Trees,
    Grass,
    Water,
    Effects,
    Particles,
    ViewDistance,
    RenderScale,
    MaxFps,
    Vsync,
    LowerIfSlow,
    Card,
    Fov,
    DynamicFov,
    Optics,
    Vtx,
    VtxPreset,
    VtxIntensity,
    Master,
    Music,
    MusicVolume,
    PropSound,
    WindSound,
    CrashSound,
    Alarms,
    AlarmVolume,
    Rates,
    Expo,
    Sensitivity,
    Deadzone,
    InvertPitch,
    Keys,
    Buttons,
    AutoShoot,
    Recalibrate,
    Phone,
    UiSize,
    OsdSize,
    OsdDetail,
    OsdLayout,
    Sticks,
    Minimap,
    Colourblind,
    ReducedFlashes,
    Place,
    Pad,
    AfterCrash,
    CrashReplay,
    PropDamage,
    BatterySag,
    Wind,
    TimeOfDay,
    BoomType,
    BoomSize,
    Clip,
    UpdateCheck,
    Drone,
    Show,
    Frame,
    Props,
    Motors,
    Battery,
    ActionCam,
    Tilt,
    FrameColour,
    Accents,
    PropColour,
    Leds,
}

pub struct Row {
    pub set: Set,
    /// above this row
    pub head: &'static str,
    pub name: &'static str,
    pub help: &'static str,
}

const fn row(set: Set, head: &'static str, name: &'static str, help: &'static str) -> Row {
    Row { set, head, name, help }
}

/// Every setting of the game, on its page.
const PAGES: [(usize, &[Row]); 9] = [
    (PICTURE, &[
        row(Set::Preset, "LOOKS", "GRAPHICS PRESET", "sets all rows of LOOKS and the render scale at once. Change single rows afterwards."),
        row(Set::Lighting, "", "LIGHTING", "sun, shadows and light from lamps. The row that costs the most speed."),
        row(Set::Trees, "", "TREES", "how many trees and bushes there are, and how far away they are seen."),
        row(Set::Grass, "", "GRASS", "how thick grass grows and how far it is seen."),
        row(Set::Water, "", "WATER", "waves, reflections and foam at the shore."),
        row(Set::Effects, "", "EFFECTS", "glow, sunbeams, dust and leaves in the air."),
        row(Set::Particles, "", "EXPLOSION PARTICLES", "how many pieces, sparks and clouds an explosion has."),
        row(Set::ViewDistance, "", "VIEW DISTANCE", "how far you see before the haze."),
        row(Set::RenderScale, "SPEED", "RENDER SCALE", "how sharp the picture is. Less than 1.00x is faster, more is smoother."),
        row(Set::MaxFps, "", "MAX FPS", "the most pictures a second. Fewer keep the computer cool and quiet."),
        row(Set::Vsync, "", "VSYNC", "waits for the screen, so that the picture does not tear."),
        row(Set::LowerIfSlow, "", "LOWER IF SLOW", "the game may lower LIGHTING when it runs slowly, and later bring yours back."),
        row(Set::Card, "", "GRAPHICS CARD", "which one draws the game, on a laptop with two."),
    ]),
    (CAMERA, &[
        row(Set::Fov, "CAMERA", "FIELD OF VIEW", "how wide the camera sees. Wide feels faster, narrow shows more far away."),
        row(Set::DynamicFov, "", "DYNAMIC FOV", "the view widens a little when you fly fast."),
        row(Set::Optics, "GOGGLES", "GOGGLE OPTICS", "the rounded dark edge of the goggles around the picture."),
        row(Set::Vtx, "ANALOG VIDEO", "ANALOG VTX", "noise and glitches of an analog video link. OFF is a clean digital picture."),
        row(Set::VtxPreset, "", "VTX PRESET", "how good the analog link is."),
        row(Set::VtxIntensity, "", "VTX INTENSITY", "how strongly the preset is seen."),
    ]),
    (SOUND, &[
        row(Set::Master, "VOLUME", "MASTER", "how loud the whole game is."),
        row(Set::Music, "", "MUSIC", "music on or off."),
        row(Set::MusicVolume, "", "MUSIC VOLUME", "how loud the music is."),
        row(Set::PropSound, "", "PROPS", "how loud motors and propellers are."),
        row(Set::WindSound, "", "WIND", "how loud wind, rain and water are."),
        row(Set::CrashSound, "", "CRASHES", "how loud crashes, explosions and guns are."),
        row(Set::Alarms, "COCKPIT ALARMS OF THE PLANES", "SET", "in the style of Boeing or Airbus. Turning it plays a sample."),
        row(Set::AlarmVolume, "", "VOLUME", "how loud the cockpit alarms are."),
    ]),
    (CONTROLS, &[
        row(Set::Rates, "STICKS", "RATE PROFILE", "how fast the drone turns with the stick at its end."),
        row(Set::Expo, "", "EXPO", "more makes the sticks softer around the middle."),
        row(Set::Sensitivity, "", "SENSITIVITY", "how strongly the drone answers to the sticks."),
        row(Set::Deadzone, "", "DEADZONE", "how far a stick moves before anything happens. More helps with a worn stick."),
        row(Set::InvertPitch, "", "INVERT PITCH", "swaps nose up and nose down."),
        row(Set::Keys, "DEVICES", "KEYS", "the keys of the keyboard. Pick an action, then press its new key."),
        row(Set::Buttons, "", "CONTROLLER BUTTONS", "pick an action, then press its new button."),
        row(Set::AutoShoot, "", "AUTO SHOOT", "Dogfight: with an FPV radio the guns fire by themselves when you point them at someone."),
        row(Set::Recalibrate, "", "RECALIBRATE", "measures the sticks of your controller or radio again."),
        row(Set::Phone, "", "PHONE CONTROLS", "touch sticks and menus for fingers: by themselves, always or never."),
    ]),
    (SCREEN, &[
        row(Set::UiSize, "SIZE", "UI SIZE", "how large menus and texts are. Ctrl with + and - does the same at any time."),
        row(Set::OsdSize, "", "OSD SIZE", "how large the numbers over the picture are in flight."),
        row(Set::OsdDetail, "IN FLIGHT", "OSD DETAIL", "how much is shown over the picture."),
        row(Set::OsdLayout, "", "OSD LAYOUT", "drag every display to where you want it, or hide it."),
        row(Set::Sticks, "", "STICKS", "shows how your sticks are moved."),
        row(Set::Minimap, "", "MINIMAP", "a small map with you, the gates and the others."),
        row(Set::Colourblind, "EASIER TO SEE", "COLOURBLIND", "gates in orange, white and black instead of green and red."),
        row(Set::ReducedFlashes, "", "REDUCED FLASHES", "softer explosions and hits; in KAMIKAZE FRONT a weak link has no flicker."),
    ]),
    (FLIGHT, &[
        row(Set::Place, "START (FREESTYLE, TRAINING, CUSTOM MAPS)", "PLACE TO START", "pick on the map where your flights begin. Races start at the pad."),
        row(Set::Pad, "", "BACK TO THE PAD", "forgets the place you chose on this map."),
        row(Set::AfterCrash, "CRASHES", "AFTER A CRASH", "REAL: you stay where you fell. The others put you back into the air."),
        row(Set::CrashReplay, "", "CRASH REPLAY", "shows a hard crash once more from outside."),
        row(Set::PropDamage, "", "PROP DAMAGE", "a hard hit cracks propellers, and the drone shakes until you repair it."),
        row(Set::BatterySag, "BATTERY", "BATTERY SAG", "the battery runs down and gets weaker under load."),
    ]),
    (WORLD, &[
        row(Set::Wind, "WEATHER", "WIND", "how strongly it blows. The heavier the drone, the less it is moved."),
        row(Set::TimeOfDay, "", "TIME OF DAY", "from dawn to night, on every map."),
        row(Set::BoomType, "EXPLOSIONS", "EXPLOSION TYPE", "how the blast of a Kamikaze looks and sounds. The damage is always the same."),
        row(Set::BoomSize, "", "EXPLOSION SIZE", "how large the blast looks. The damage is always the same."),
    ]),
    (CLIPS, &[
        row(Set::Clip, "CLIPS", "SAVE CLIP", "a key saves the last seconds of your flight as a video. Needs some memory."),
        row(Set::UpdateCheck, "UPDATES", "UPDATE CHECK", "looks for a new version now and then. Nothing is installed by itself."),
    ]),
    (GARAGE, &[
        row(Set::Drone, "AIRCRAFT", "DRONE", "size and weight. The smallest fly indoors, the largest carry a camera far."),
        row(Set::Show, "", "SHOW", "all aircraft, or only those under 250 g with your parts."),
        row(Set::Frame, "PARTS", "FRAME", "the shape of the frame. It changes weight and drag a little."),
        row(Set::Props, "", "PROPS", "more blades grip better, fewer are faster."),
        row(Set::Motors, "", "MOTORS", "more KV is faster and drains the battery sooner."),
        row(Set::Battery, "", "BATTERY", "a larger one lasts longer and weighs more."),
        row(Set::ActionCam, "", "ACTION CAM", "a camera on top, a light one, or none. Weight that you feel."),
        row(Set::Tilt, "", "CAMERA TILT", "how far the camera looks up. More is for fast flying."),
        row(Set::FrameColour, "COLOURS", "FRAME COLOUR", "only looks."),
        row(Set::Accents, "", "ACCENTS", "only looks."),
        row(Set::PropColour, "", "PROP COLOUR", "only looks."),
        row(Set::Leds, "", "LEDS", "only looks. Seen best at night."),
    ]),
];

/// The rows of a page as they are now: for an aeroplane it has no frame, and
/// some rows are only for some computers.
pub fn rows(page: usize, wing: bool) -> Vec<&'static Row> {
    let there = |s: Set| match s {
        Set::Frame => !wing,
        Set::Card => gpu::row().is_some(),
        Set::Phone => cfg!(target_arch = "wasm32"),
        Set::UpdateCheck => !cfg!(target_arch = "wasm32"),
        _ => true,
    };
    PAGES.iter().find(|p| p.0 == page).map_or(Vec::new(), |p| p.1.iter().filter(|r| there(r.set)).collect())
}

/// What belongs to an aircraft; the garage has one row more.
pub fn parts(wing: bool) -> Vec<&'static Row> {
    rows(GARAGE, wing).into_iter().filter(|r| r.set != Set::Show).collect()
}

/// The row on its page.
pub fn at(page: usize, set: Set) -> usize {
    rows(page, false).iter().position(|r| r.set == set).unwrap_or(0)
}

/// An aeroplane's rows have other names.
fn name(r: &Row, wing: bool) -> &'static str {
    match r.set {
        Set::Drone if wing => "AIRCRAFT",
        Set::Motors if wing => "MOTOR",
        Set::FrameColour if wing => "AIRFRAME COLOUR",
        _ => r.name,
    }
}

/// Does a row open something instead of turning?
pub fn opens(set: Set) -> bool {
    matches!(set, Set::Keys | Set::Buttons | Set::Recalibrate | Set::OsdLayout | Set::Place | Set::Pad)
}

/// What is not in the options but shown or needed with them.
pub struct Around<'a> {
    pub online: bool,
    pub pace: &'a pace::Pace,
    pub calibrated: bool,
    /// the map that has a place to start, if this one has
    pub place: Option<String>,
}

fn onoff(b: bool) -> String {
    if b { "ON" } else { "OFF" }.into()
}

fn percent(v: f32) -> String {
    format!("{}%", (v * 100.0).round() as i32)
}

impl Opts {
    /// How full the bar of a volume is.
    fn bar(&self, set: Set) -> Option<f32> {
        Some(match set {
            Set::Master => AUDIO_LEVELS[self.audio],
            Set::MusicVolume => VOL_LEVELS[self.vol_music],
            Set::PropSound => VOL_LEVELS[self.vol_props],
            Set::WindSound => VOL_LEVELS[self.vol_wind],
            Set::CrashSound => VOL_LEVELS[self.vol_crash],
            Set::AlarmVolume => VOL_LEVELS[self.vol_alarms],
            _ => return None,
        })
    }

    pub fn value(&self, set: Set, a: &Around) -> String {
        let b = &self.drone_build;
        let wing = is_wing(self.drone_class);
        match set {
            Set::Preset => GFX_PRESET_NAMES[self.gfx_preset].into(),
            Set::Lighting => RT_QUALITY_NAMES[self.rt].into(),
            Set::Trees => QUALITY_TIER_NAMES[self.foliage_q].into(),
            Set::Grass => nature::GRASS_NAMES[self.grass_q].into(),
            Set::Water => nature::WATER_NAMES[self.water_q].into(),
            Set::Effects => QUALITY_TIER_NAMES[self.post_fx].into(),
            Set::Particles => QUALITY_TIER_NAMES[self.boom.parts as usize].into(),
            Set::ViewDistance => VIEW_DIST_NAMES[self.view_dist].into(),
            Set::RenderScale => format!("{:.2}x", RENDER_SCALES[self.rscale]),
            Set::MaxFps => a.pace.cap_row(FPS_CAPS[self.fps_cap], self.vsync),
            Set::Vsync => a.pace.row(self.vsync),
            Set::LowerIfSlow => onoff(light::ON && self.rt_auto == Some(true)),
            Set::Card => gpu::row().unwrap_or_default(),
            Set::Fov => format!("{} deg", FOV_LEVELS[self.fov] as i32),
            Set::DynamicFov => onoff(self.dyn_fov),
            Set::Optics => onoff(self.goggle),
            Set::Vtx => onoff(self.vtx),
            Set::VtxPreset => VTX_PRESET_NAMES[self.vtx_preset as usize].into(),
            Set::VtxIntensity => percent(VTX_INTENSITY_LEVELS[self.vtx_intensity]),
            Set::Master | Set::MusicVolume | Set::PropSound | Set::WindSound | Set::CrashSound | Set::AlarmVolume => percent(self.bar(set).unwrap_or(0.0)),
            Set::Music => onoff(self.music),
            Set::Alarms => alarms::SETS[self.alarms].into(),
            Set::Rates => RATE_PROFILE_NAMES[self.rate].into(),
            Set::Expo => format!("{:.2}", EXPO_LEVELS[self.expo]),
            Set::Sensitivity => percent(SENS_LEVELS[self.sens]),
            Set::Deadzone => percent(DEADZONE_LEVELS[self.dz]),
            Set::InvertPitch => onoff(self.invert),
            Set::Keys => if self.keys == key_binds_defaults() { "DEFAULT" } else { "CUSTOM" }.into(),
            Set::Buttons => if self.pad_binds == pad_binds_defaults() { "DEFAULT" } else { "CUSTOM" }.into(),
            Set::AutoShoot => if self.auto_shoot { "WITH A RADIO" } else { "OFF" }.into(),
            Set::Recalibrate => if a.calibrated { "SAVED" } else { "NOT SET" }.into(),
            #[cfg(target_arch = "wasm32")]
            Set::Phone => platform::phone_controls(0).into(),
            #[cfg(not(target_arch = "wasm32"))]
            Set::Phone => String::new(),
            Set::UiSize => scale::rows(self.ui_size, self.osd_size)[0].clone(),
            Set::OsdSize => scale::rows(self.ui_size, self.osd_size)[1].clone(),
            Set::OsdDetail => OSD_MODE_NAMES[self.osd_mode].into(),
            Set::OsdLayout => if self.osd_layout == osd_layout_defaults() { "DEFAULT" } else { "CUSTOM" }.into(),
            Set::Sticks => onoff(self.sticks),
            Set::Minimap => onoff(self.minimap),
            Set::Colourblind => onoff(self.cb_gates),
            Set::ReducedFlashes => onoff(self.boom.soft),
            Set::Place => "OPEN THE MAP".into(),
            Set::Pad => a.place.as_ref().map_or("NO PLACE CHOSEN".into(), |m| format!("ON {m}")),
            Set::AfterCrash => down::row(self.after_crash),
            Set::CrashReplay => onoff(self.crash_replay),
            Set::PropDamage => pause::always_row(self.prop_dmg, a.online).into(),
            Set::BatterySag => pause::always_row(self.batt_sim, a.online).into(),
            Set::Wind => WIND_PRESET_NAMES[self.wind].into(),
            Set::TimeOfDay => TIME_OF_DAY_NAMES[self.time_of_day].into(),
            Set::BoomType => boom::name(self.boom.kind).into(),
            Set::BoomSize => boom::SIZE_NAMES[self.boom.size as usize].into(),
            Set::Clip => {
                let t = capture::replay_label(self.replay_buf);
                if self.replay_buf == 0 || touch::on() { t } else { format!("{t}, KEY {}", key_name(key_from_code(self.keys.replay))) }
            }
            Set::UpdateCheck => onoff(self.update_check),
            Set::Drone => DRONE_SPECS[self.drone_class].name.into(),
            Set::Show => if self.only_light { "ONLY UNDER 250 g" } else { "ALL DRONES" }.into(),
            Set::Frame => FRAME_STYLE_NAMES[b.frame_style].into(),
            Set::Props => PROP_STYLE_NAMES[b.prop_style].into(),
            Set::Motors => (if wing { wing::KV_NAMES } else { MOTOR_KV_NAMES })[b.motor_kv].into(),
            Set::Battery if wing => format!("{:.0} mAh", effective_drone_spec(DRONE_SPECS[self.drone_class], wing::build_for(self.drone_class, *b)).batt_mah),
            Set::Battery => BATT_SPEC_NAMES[b.batt_spec].into(),
            Set::ActionCam => CAM_MOUNT_NAMES[b.cam_mount].into(),
            Set::Tilt => format!("{} deg", CAM_TILTS[self.cam_tilt] as i32),
            Set::FrameColour => FRAME_COL_NAMES[b.frame_col].into(),
            Set::Accents => ACCENT_COL_NAMES[b.accent_col].into(),
            Set::PropColour => PROP_COL_NAMES[b.prop_col].into(),
            Set::Leds => LED_COL_NAMES[b.led_col].into(),
        }
    }

    /// The next value of a row, or the one before.
    pub fn turn(&mut self, set: Set, dir: i32, online: bool) {
        let up = |i: &mut usize, n: usize| *i = (*i as i32 + dir).rem_euclid(n as i32) as usize;
        let up8 = |i: &mut u8, n: usize| *i = (*i as i32 + dir).rem_euclid(n as i32) as u8;
        let b = &mut self.drone_build;
        match set {
            Set::Preset => {
                up(&mut self.gfx_preset, GFX_PRESET_NAMES.len());
                (self.rscale, self.rt, self.foliage_q, self.grass_q, self.water_q, self.post_fx, self.view_dist) = match self.gfx_preset {
                    0 => (0, 1, 0, 1, 0, 0, 0),
                    1 => (1, 2, 1, 2, 1, 1, 1),
                    2 => (1, 3, 2, 3, 2, 2, 2),
                    3 => (2, 3, 3, 4, 2, 3, 3),
                    _ => (2, 4, 3, 4, 2, 3, 3),
                };
                (self.rt_auto, self.own_light) = (Some(false), [0, 0]);
                self.boom.parts = self.gfx_preset.min(3) as u8;
            }
            Set::Lighting => {
                up(&mut self.rt, RT_QUALITY_NAMES.len());
                (self.rt_auto, self.own_light) = (Some(false), [0, 0]);
            }
            Set::Trees => up(&mut self.foliage_q, QUALITY_TIER_NAMES.len()),
            Set::Grass => up(&mut self.grass_q, nature::GRASS_NAMES.len()),
            Set::Water => up(&mut self.water_q, nature::WATER_NAMES.len()),
            Set::Effects => up(&mut self.post_fx, QUALITY_TIER_NAMES.len()),
            Set::Particles => self.boom.cycle(2, dir),
            Set::ViewDistance => up(&mut self.view_dist, VIEW_DIST_NAMES.len()),
            Set::RenderScale => {
                up(&mut self.rscale, RENDER_SCALES.len());
                (self.rt_auto, self.own_light) = (Some(false), [0, 0]);
            }
            Set::MaxFps => up(&mut self.fps_cap, FPS_CAPS.len()),
            Set::Vsync => self.vsync ^= pace::free(),
            Set::LowerIfSlow => (self.rt_auto, self.own_light) = (Some(self.rt_auto != Some(true) && light::ON), [0, 0]),
            Set::Card => gpu::cycle(),
            Set::Fov => up(&mut self.fov, FOV_LEVELS.len()),
            Set::DynamicFov => self.dyn_fov ^= true,
            Set::Optics => self.goggle ^= true,
            Set::Vtx => self.vtx ^= true,
            Set::VtxPreset => up8(&mut self.vtx_preset, VTX_PRESET_NAMES.len()),
            Set::VtxIntensity => up(&mut self.vtx_intensity, VTX_INTENSITY_LEVELS.len()),
            Set::Master => up(&mut self.audio, AUDIO_LEVELS.len()),
            Set::Music => {
                self.music ^= true;
                if self.music && self.vol_music == 0 {
                    self.vol_music = default_vol_full();
                }
            }
            Set::MusicVolume => {
                up(&mut self.vol_music, VOL_LEVELS.len());
                self.music = self.vol_music > 0;
            }
            Set::PropSound => up(&mut self.vol_props, VOL_LEVELS.len()),
            Set::WindSound => up(&mut self.vol_wind, VOL_LEVELS.len()),
            Set::CrashSound => up(&mut self.vol_crash, VOL_LEVELS.len()),
            Set::Alarms => up(&mut self.alarms, alarms::SETS.len()),
            Set::AlarmVolume => up(&mut self.vol_alarms, VOL_LEVELS.len()),
            Set::Rates => up(&mut self.rate, RATE_PROFILE_NAMES.len()),
            Set::Expo => up(&mut self.expo, EXPO_LEVELS.len()),
            Set::Sensitivity => up(&mut self.sens, SENS_LEVELS.len()),
            Set::Deadzone => up(&mut self.dz, DEADZONE_LEVELS.len()),
            Set::InvertPitch => self.invert ^= true,
            Set::AutoShoot => self.auto_shoot ^= true,
            // (the main loop opens these)
            Set::Keys | Set::Buttons | Set::Recalibrate | Set::OsdLayout | Set::Place | Set::Pad => {}
            Set::Phone => {
                #[cfg(target_arch = "wasm32")]
                platform::phone_controls(dir);
            }
            Set::UiSize => self.ui_size = scale::turn(scale::now().base, scale::now().most, self.ui_size, dir),
            Set::OsdSize => self.osd_size = scale::turn(scale::now().base, scale::now().osd_most, self.osd_size, dir),
            Set::OsdDetail => up(&mut self.osd_mode, OSD_MODE_NAMES.len()),
            Set::Sticks => self.sticks ^= true,
            Set::Minimap => self.minimap ^= true,
            Set::Colourblind => self.cb_gates ^= true,
            Set::ReducedFlashes => self.boom.cycle(3, dir),
            Set::AfterCrash => up(&mut self.after_crash, down::NAMES.len()),
            Set::CrashReplay => self.crash_replay ^= true,
            Set::PropDamage => self.prop_dmg ^= !online,
            Set::BatterySag => self.batt_sim ^= !online,
            Set::Wind => up(&mut self.wind, WIND_PRESET_NAMES.len()),
            Set::TimeOfDay => {
                up(&mut self.time_of_day, TIME_OF_DAY_NAMES.len());
                self.night = self.time_of_day == 5;
            }
            Set::BoomType => self.boom.cycle(0, dir),
            Set::BoomSize => self.boom.cycle(1, dir),
            Set::Clip => up(&mut self.replay_buf, capture::REPLAY_SECS.len()),
            Set::UpdateCheck => self.update_check ^= true,
            Set::Drone => {
                let to = turn_class(self.drone_class, dir, self.only_light.then_some(*b));
                *b = b.moved(self.drone_class, to);
                self.drone_class = to;
            }
            Set::Show => self.only_light ^= true,
            Set::Frame => up(&mut b.frame_style, FRAME_STYLE_NAMES.len()),
            Set::Props => up(&mut b.prop_style, PROP_STYLE_NAMES.len()),
            Set::Motors => up(&mut b.motor_kv, MOTOR_KV_NAMES.len()),
            Set::Battery => up(&mut b.batt_spec, BATT_SPEC_NAMES.len()),
            Set::ActionCam => up(&mut b.cam_mount, CAM_MOUNT_NAMES.len()),
            Set::Tilt => up(&mut self.cam_tilt, CAM_TILTS.len()),
            Set::FrameColour => up(&mut b.frame_col, FRAME_COL_NAMES.len()),
            Set::Accents => up(&mut b.accent_col, ACCENT_COL_NAMES.len()),
            Set::PropColour => up(&mut b.prop_col, PROP_COL_NAMES.len()),
            Set::Leds => up(&mut b.led_col, LED_COL_NAMES.len()),
        }
    }

    pub fn lines(&self, rows: &[&'static Row], a: &Around) -> Vec<Line> {
        let wing = is_wing(self.drone_class);
        rows.iter()
            .map(|r| Line {
                head: r.head.into(),
                name: name(r, wing).into(),
                value: self.value(r.set, a),
                kind: if opens(r.set) { Kind::Go } else { self.bar(r.set).map_or(Kind::Set, Kind::Bar) },
                help: r.help.into(),
            })
            .collect()
    }
}

// ---- a page's rows ----

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// opens or starts something
    Go,
    /// has a value that turns
    Set,
    /// the same with a bar, 0 to 1
    Bar(f32),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub head: String,
    pub name: String,
    pub value: String,
    pub kind: Kind,
    pub help: String,
}

impl Line {
    pub fn go(name: impl Into<String>) -> Line {
        Line { head: String::new(), name: name.into(), value: String::new(), kind: Kind::Go, help: String::new() }
    }

    /// From "LABEL           VALUE", as the other pages have them.
    pub fn split(text: &str, set: bool) -> Line {
        let (name, value) = touch::split(text);
        Line { value: value.unwrap_or("").into(), kind: if set { Kind::Set } else { Kind::Go }, ..Line::go(name) }
    }

    pub fn turns(&self) -> bool {
        self.kind != Kind::Go
    }
}

/// `head` above the first of `lines`.
pub fn headed(head: &str, mut lines: Vec<Line>) -> Vec<Line> {
    if let Some(l) = lines.first_mut() {
        l.head = head.into();
    }
    lines
}

// ---- where everything is ----

pub const GREEN: Color = Color::new(0.45, 1.0, 0.6, 1.0);
const PLAIN: Color = Color::new(0.78, 0.81, 0.84, 1.0);
const DIM: Color = Color::new(0.55, 0.59, 0.64, 1.0);
const AMBER: Color = Color::new(1.0, 0.80, 0.42, 1.0);
const LINE: Color = Color::new(0.19, 0.22, 0.25, 1.0);
const PICKED: Color = Color::new(0.11, 0.21, 0.17, 1.0);
const UNDER: Color = Color::new(0.12, 0.15, 0.17, 1.0);

/// width of a letter of the game's font, times its size
const LETTER: f32 = 0.4375;
const HEAD: f32 = 25.0;
/// size of the letters of the rows
const ROW: f32 = 22.0;

pub fn width(t: &str, size: f32) -> f32 {
    t.chars().count() as f32 * size * LETTER
}

/// Letters of a value: a long one gets smaller ones before it is cut.
fn fit(t: &str, w: f32) -> f32 {
    (w / width(t, 1.0).max(0.1)).floor().clamp(17.0, ROW)
}

/// As much of a text as there is room for.
pub fn cut(t: &str, w: f32, size: f32) -> String {
    let n = (w / (size * LETTER)).max(0.0) as usize;
    if t.chars().count() <= n { t.into() } else { t.chars().take(n.saturating_sub(2)).collect::<String>().trim_end().to_string() + ".." }
}

#[derive(Clone, Copy, Debug)]
pub struct Lay {
    all: Rect,
    /// right of the entries
    pub body: Rect,
    help: Rect,
}

/// What the pointer is on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Tab(usize),
    /// at the left
    Entry(usize),
    Row(usize),
    /// the arrow back beside a value
    Less(usize),
}

pub fn lay(sw: f32, sh: f32) -> Lay {
    let (w, h) = ((sw - 72.0).min(1240.0), sh.min(860.0));
    let all = Rect::new(((sw - w) / 2.0).round(), ((sh - h) / 2.0).round(), w, h);
    let help = Rect::new(all.x, all.bottom() - 80.0, w, 32.0);
    let top = all.y + 120.0;
    Lay { all, body: Rect::new(all.x + 262.0, top, w - 262.0, help.y - 10.0 - top), help }
}

pub fn here() -> Lay {
    lay(screen_width(), screen_height())
}

/// Pages with something beside their rows.
pub fn beside(tab: usize, page: usize) -> bool {
    match page {
        MAPS | COURSES | WORLD | DOGFIGHT | FRONT => true,
        p if p == minigames::MENU => tab != CREATE,
        p => loadout::turntable(p) || shelf::is_page(p),
    }
}

impl Lay {
    pub fn tab(&self, i: usize) -> Rect {
        let x: f32 = TABS[..i].iter().map(|t| width(t, 24.0) + 44.0).sum();
        Rect::new(self.all.x - 12.0 + x, self.all.y + 62.0, width(TABS[i], 24.0) + 24.0, 38.0)
    }

    pub fn entry(&self, i: usize) -> Rect {
        Rect::new(self.all.x, self.body.y + 2.0 + i as f32 * 38.0, 238.0, 34.0)
    }

    /// The place of the rows, and what is free beside them.
    pub fn split(&self, two: bool) -> (Rect, Rect) {
        let b = self.body;
        if !two {
            return (b, Rect::new(b.right(), b.y, 0.0, 0.0));
        }
        let w = (b.w * 0.46).clamp(360.0, 440.0).round();
        (Rect::new(b.x, b.y, b.w - w - 22.0, b.h), Rect::new(b.right() - w, b.y + 2.0, w, b.h - 4.0))
    }
}

pub struct Slot {
    pub i: usize,
    pub r: Rect,
    /// base line of the heading above it
    head: Option<f32>,
}

pub struct List {
    pub slots: Vec<Slot>,
    n: usize,
    area: Rect,
}

fn heights(lines: &[Line], area: Rect) -> (f32, bool) {
    let heads = lines.iter().filter(|l| !l.head.is_empty()).count() as f32 * HEAD;
    let step = ((area.h - heads) / lines.len().max(1) as f32).floor();
    if step >= 27.0 { (step.min(34.0), true) } else { (32.0, false) }
}

/// The rows that are shown in `area`, `sel` among them. `top` is the first one
/// if there are more than fit, and stays unless it has to move.
pub fn list(lines: &[Line], sel: usize, top: &mut usize, area: Rect) -> List {
    let (step, all) = heights(lines, area);
    // below a list that goes on is a line that says so
    let bottom = area.bottom() - if all { 0.0 } else { 22.0 };
    let from = |top: usize| {
        let (mut y, mut out) = (area.y, Vec::new());
        for (i, l) in lines.iter().enumerate().skip(top) {
            let head = !l.head.is_empty();
            let h = if head { HEAD } else { 0.0 };
            if y + h + step > bottom + 0.5 {
                break;
            }
            out.push(Slot { i, r: Rect::new(area.x, y + h, area.w, step - 2.0), head: head.then_some(y + HEAD - 9.0) });
            y += h + step;
        }
        out
    };
    let last = |s: &Vec<Slot>| s.last().map_or(0, |s| s.i);
    let sel = sel.min(lines.len().saturating_sub(1));
    *top = if all { 0 } else { (*top).min(sel) };
    let mut slots = from(*top);
    while last(&slots) < sel && *top < sel {
        *top += 1;
        slots = from(*top);
    }
    // no empty lines at the end
    while *top > 0 && last(&slots) + 1 == lines.len() && last(&from(*top - 1)) + 1 == lines.len() {
        *top -= 1;
        slots = from(*top);
    }
    List { slots, n: lines.len(), area }
}

/// The wheel: the list moves, and the choice with it if it would go out.
pub fn wheel(lines: &[Line], sel: usize, top: &mut usize, dir: i32, area: Rect) -> usize {
    if heights(lines, area).1 {
        return sel;
    }
    let to = (*top as i32 + dir).clamp(0, lines.len() as i32 - 1) as usize;
    *top = to;
    let l = list(lines, to, top, area);
    let (a, b) = (l.slots.first().map_or(0, |s| s.i), l.slots.last().map_or(0, |s| s.i));
    sel.clamp(a, b)
}

/// Where the values begin.
fn values(area: Rect) -> f32 {
    area.x + if area.w > 600.0 { 330.0 } else { 178.0 }
}

impl List {
    /// The arrow back of the picked row.
    fn less(r: Rect, area: Rect) -> Rect {
        Rect::new(values(area) - 26.0, r.y, 28.0, r.h)
    }

    pub fn hit(&self, lines: &[Line], sel: Option<usize>, at: Vec2) -> Option<Hit> {
        let s = self.slots.iter().find(|s| s.r.contains(at))?;
        let less = sel == Some(s.i) && lines.get(s.i).is_some_and(Line::turns) && List::less(s.r, self.area).contains(at);
        Some(if less { Hit::Less(s.i) } else { Hit::Row(s.i) })
    }

    /// `sel` is None as long as the page is only looked at from its entry.
    pub fn draw(&self, lines: &[Line], sel: Option<usize>, hov: Option<usize>) {
        let (a, vx) = (self.area, values(self.area));
        for s in &self.slots {
            let Some(l) = lines.get(s.i) else { continue };
            if let Some(y) = s.head {
                let w = draw_text(&l.head, a.x + 2.0, y, 16.0, DIM).width;
                draw_line(a.x + w + 12.0, y - 4.0, a.right(), y - 4.0, 1.0, LINE);
            }
            let on = sel == Some(s.i);
            if on || hov == Some(s.i) {
                draw_rectangle(s.r.x, s.r.y, s.r.w, s.r.h, if on { PICKED } else { UNDER });
            }
            let col = if on { GREEN } else if sel.is_some() { PLAIN } else { Color { a: 0.72, ..PLAIN } };
            let y = (s.r.y + s.r.h * 0.5 + 7.0).round();
            let room = if l.value.is_empty() { a.w - 20.0 } else { vx - a.x - 32.0 };
            draw_text(&cut(&l.name, room, ROW), a.x + 10.0, y, ROW, col);
            let mut x = vx;
            if let Kind::Bar(k) = l.kind {
                for i in 0..12 {
                    let full = (i as f32) < (k * 12.0).round();
                    draw_rectangle(x + i as f32 * 11.0, y - 13.0, 8.0, 14.0, if full { Color { a: col.a, ..GREEN } } else { LINE });
                }
                x += 148.0;
            }
            // room for the arrow behind it
            let room = a.right() - x - 22.0;
            let size = fit(&l.value, room);
            let w = draw_text(&cut(&l.value, room, size), x, y, size, col).width;
            match l.kind {
                Kind::Go if !l.value.is_empty() => _ = draw_text(">", x + w + 10.0, y, ROW, if on { GREEN } else { DIM }),
                Kind::Go => {}
                _ if on => {
                    draw_text("<", vx - 20.0, y, ROW, GREEN);
                    draw_text(">", x + w + 10.0, y, ROW, GREEN);
                }
                _ => {}
            }
        }
        // where in a longer list this is
        if let (Some(f), Some(e)) = (self.slots.first(), self.slots.last()) {
            if self.slots.len() < self.n {
                let h = a.h - 22.0;
                let (k, bar) = (h / self.n as f32, self.slots.len() as f32);
                draw_rectangle(a.right() + 5.0, a.y, 4.0, h, LINE);
                draw_rectangle(a.right() + 5.0, a.y + f.i as f32 * k, 4.0, bar * k, GREEN);
                let more = match (f.i > 0, e.i + 1 < self.n) {
                    (false, _) => "MORE BELOW",
                    (_, false) => "MORE ABOVE",
                    _ => "MORE ABOVE AND BELOW",
                };
                draw_text(&format!("{} TO {} OF {}   {more}", f.i + 1, e.i + 1, self.n), a.x + 10.0, a.bottom() - 4.0, 16.0, AMBER);
            }
        }
    }
}

/// What the pointer is on, of tabs and entries.
pub fn hit(l: &Lay, entries: usize, at: Vec2) -> Option<Hit> {
    (0..TABS.len()).find(|&i| l.tab(i).contains(at)).map(Hit::Tab).or_else(|| (0..entries).find(|&i| l.entry(i).contains(at)).map(Hit::Entry))
}

/// Title, tabs and entries. `open`: one of the pages has the keys.
pub fn draw_frame(l: &Lay, map: &str, tab: usize, entries: &[&Entry], sel: usize, open: bool, hov: Option<Hit>) {
    let a = l.all;
    draw_text("BOSCO TECH FPV", a.x, a.y + 46.0, 40.0, Color::new(0.95, 0.35, 0.15, 1.0));
    let map = cut(map, a.w - 330.0, ROW);
    draw_text(&map, a.right() - width(&map, ROW), a.y + 44.0, ROW, PLAIN);
    for (i, t) in TABS.iter().enumerate() {
        let r = l.tab(i);
        let on = i == tab;
        draw_text(*t, r.x + 12.0, r.y + 26.0, 24.0, if on { GREEN } else if hov == Some(Hit::Tab(i)) { PLAIN } else { DIM });
        if on {
            draw_rectangle(r.x + 12.0, r.y + 34.0, r.w - 24.0, 3.0, GREEN);
        }
    }
    draw_line(a.x, a.y + 108.0, a.right(), a.y + 108.0, 1.0, LINE);
    draw_line(a.x + 250.0, l.body.y, a.x + 250.0, l.body.bottom(), 1.0, LINE);
    for (i, e) in entries.iter().enumerate() {
        let r = l.entry(i);
        let on = i == sel;
        if on || hov == Some(Hit::Entry(i)) {
            draw_rectangle(r.x, r.y, r.w, r.h, if on && !open { PICKED } else { UNDER });
        }
        if on {
            draw_rectangle(r.x, r.y, 3.0, r.h, GREEN);
        }
        draw_text(e.name, r.x + 16.0, r.y + 24.0, 24.0, if on { GREEN } else { PLAIN });
    }
}

/// The two lines at the bottom: what is picked, and the keys.
pub fn draw_help(l: &Lay, help: &str, keys: &str) {
    let r = l.help;
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.085, 0.11, 0.13, 1.0));
    draw_text(&cut(help, r.w - 28.0, 18.0), r.x + 14.0, r.y + 21.0, 18.0, AMBER);
    draw_text(&cut(keys, r.w, 16.0), r.x, l.all.bottom() - 20.0, 16.0, DIM);
}

/// An entry without a page: what it does, and a text it has.
pub fn draw_about(l: &Lay, e: &Entry, text: Option<&str>) -> f32 {
    let b = l.body;
    draw_text(e.name, b.x + 6.0, b.y + 28.0, 28.0, GREEN);
    let mut y = b.y + 60.0;
    for t in shelf::wrap(e.help, b.w - 12.0, 20.0) {
        draw_text(&t, b.x + 6.0, y, 20.0, PLAIN);
        y += 26.0;
    }
    if let Some(t) = text {
        draw_rectangle(b.x + 6.0, y - 8.0, (b.w - 12.0).min(560.0), 34.0, UNDER);
        draw_text(&cut(t, (b.w - 32.0).min(540.0), ROW), b.x + 16.0, y + 15.0, ROW, WHITE);
        y += 48.0;
    }
    y
}

// ---- controllers ----

/// What a controller asked for in a menu.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Nav {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub ok: bool,
    pub back: bool,
    pub prev: bool,
    pub next: bool,
}

/// Turns the buttons and sticks of a controller or radio into steps through a
/// menu. (On a phone the page does that, see web/touch.js.)
#[derive(Default)]
pub struct Steps {
    was: [bool; 8],
    /// until a direction that is held steps again, s
    again: f32,
}

impl Steps {
    /// Every frame. `stick`: roll and pitch, right and forward positive, and
    /// `yaw`. While somebody flies with them (`flies`) they mean nothing here,
    /// and neither do the buttons of a radio, which may be switches.
    pub fn step(&mut self, raw: Option<[i16; 8]>, buttons: u32, radio: bool, stick: Vec2, yaw: f32, flies: bool, open: bool, dt: f32) -> Nav {
        let there = raw.is_some();
        let raw = raw.unwrap_or_default().map(|v| v as f32 / 32767.0);
        let b = |i: u32| there && !radio && buttons >> i & 1 != 0;
        let far = |v: f32| there && !flies && v > 0.65;
        // the left stick and the cross of a gamepad; of a radio the right one
        let (x, y) = if radio { (stick.x, stick.y) } else { (raw[0], -raw[1]) };
        let cross = |i: usize, s: f32| there && !radio && raw[i] * s > 0.5;
        let now = [
            far(y) || cross(7, -1.0),
            far(-y) || cross(7, 1.0),
            far(-x) || cross(6, -1.0),
            far(x) || cross(6, 1.0),
            b(0) || radio && far(yaw),
            b(1) || radio && far(-yaw),
            b(4),
            b(5),
        ];
        let mut out = [false; 8];
        self.again -= dt;
        for i in 0..8 {
            // what was held before the menu came is no press in it
            let fresh = now[i] && !self.was[i];
            if fresh || now[i] && i < 4 && self.again <= 0.0 {
                out[i] = open;
                self.again = if fresh { 0.45 } else { 0.13 };
            }
        }
        self.was = now;
        if !open {
            self.again = 0.45;
        }
        let [up, down, left, right, ok, back, prev, next] = out;
        Nav { up, down, left, right, ok, back, prev, next }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> impl Iterator<Item = (usize, &'static Row)> {
        PAGES.iter().flat_map(|(p, l)| l.iter().map(move |r| (*p, r)))
    }

    fn around(pace: &pace::Pace) -> Around<'_> {
        Around { online: false, pace, calibrated: false, place: None }
    }

    #[test]
    fn every_page_has_a_number_of_its_own() {
        let mut all = vec![
            0, MAPS, COURSES, NEWS, GHOSTS, TRACK, KEYS, PICTURE, SOUND, CONTROLS, GARAGE, SCREEN, WORLD, BUTTONS, OSD, DOGFIGHT, CAMERA, FLIGHT, CLIPS, FRONT,
            loadout::MENU, loadout::DOGFIGHT, loadout::KAMIKAZE, boom::MENU, update_page::MENU, shelf::MAPS, shelf::GAME, shelf::ARRIVED, shelf::DELETE, minigames::MENU,
        ];
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
    }

    #[test]
    fn every_setting_is_there_once_with_a_help_text() {
        // (Leds is the last of them)
        let n = Set::Leds as usize + 1;
        let mut seen = vec![0; n];
        all().for_each(|(_, r)| seen[r.set as usize] += 1);
        assert!(seen.iter().all(|&s| s == 1), "{seen:?}");
        assert_eq!(n, 69);
        for (p, l) in PAGES {
            assert!(!l[0].head.is_empty(), "page {p} begins with a heading");
            // its page can be reached from an entry
            assert_eq!(ENTRIES.iter().flat_map(|t| t.iter()).filter(|e| e.page == p).count(), 1, "page {p}");
            for r in l {
                assert!(r.help.len() > 8 && r.name.len() + r.help.len() < 118 && r.help.ends_with('.'), "{}: {}", r.name, r.help);
                assert_eq!(l.iter().filter(|o| o.name == r.name).count(), 1, "{} twice on a page", r.name);
            }
        }
        for e in ENTRIES.iter().flat_map(|t| t.iter()) {
            assert!(e.help.len() > 8 && e.help.len() < 118 && width(e.name, 24.0) < 216.0, "{}", e.name);
        }
    }

    #[test]
    fn every_row_changes_its_setting_and_comes_round() {
        let (pace, json) = (pace::Pace::default(), |o: &Opts| serde_json::to_value(o).unwrap());
        for (_, r) in all() {
            // these ask the system or the browser, or open a page
            if opens(r.set) || matches!(r.set, Set::Card | Set::Phone) {
                continue;
            }
            for dir in [1, -1] {
                let mut o = opts_defaults();
                let (was, text) = (json(&o), o.value(r.set, &around(&pace)));
                o.turn(r.set, dir, false);
                // (nor can VSYNC be turned where the environment says)
                let still = r.set == Set::Vsync && !pace::free();
                assert!(json(&o) != was || still, "{:?} changes nothing", r.set);
                if r.set != Set::Vsync {
                    assert_ne!(o.value(r.set, &around(&pace)), text, "{:?} is not seen", r.set);
                }
                o.turn(r.set, -dir, false);
                assert!(r.set == Set::LowerIfSlow || still || o.value(r.set, &around(&pace)) == text, "{:?} there and back", r.set);
                // never out of its range
                for _ in 0..60 {
                    o.turn(r.set, dir, false);
                    assert!(!o.value(r.set, &around(&pace)).is_empty(), "{:?}", r.set);
                }
            }
        }
    }

    #[test]
    fn a_row_changes_nothing_else() {
        // what hangs together: the preset, music and its volume, a new size of
        // drone with its parts, and a choice that ends LOWER IF SLOW
        let extra = |s: Set| match s {
            Set::Preset => 9,
            Set::Lighting | Set::RenderScale | Set::MusicVolume | Set::Music | Set::Drone | Set::TimeOfDay => 2,
            _ => 1,
        };
        for (_, r) in all().filter(|r| !opens(r.1.set) && !matches!(r.1.set, Set::Card | Set::Phone)) {
            let mut o = opts_defaults();
            let was = serde_json::to_value(&o).unwrap();
            o.turn(r.set, 1, false);
            let now = serde_json::to_value(&o).unwrap();
            let n = was.as_object().unwrap().iter().filter(|(k, v)| now[k.as_str()] != **v).count();
            assert!(n <= extra(r.set), "{:?} changed {n} options", r.set);
        }
    }

    #[test]
    fn online_the_damage_cannot_be_switched_off() {
        let pace = pace::Pace::default();
        for s in [Set::PropDamage, Set::BatterySag] {
            let mut o = opts_defaults();
            o.turn(s, 1, true);
            assert!(o.prop_dmg && o.batt_sim);
            o.turn(s, 1, false);
            assert_eq!(o.value(s, &Around { online: true, ..around(&pace) }), "ON (ALWAYS ON ONLINE)");
            assert_eq!(o.value(s, &around(&pace)), "OFF");
        }
    }

    const ROOMS: [(f32, f32); 6] = [(1180.0, 720.0), (1280.0, 720.0), (1180.0, 885.0), (1920.0, 1080.0), (3440.0, 1440.0), (3840.0, 2160.0)];

    #[test]
    fn all_settings_of_a_page_are_seen_at_once() {
        let (pace, o) = (pace::Pace::default(), opts_defaults());
        for (sw, sh) in ROOMS {
            let l = lay(sw, sh);
            assert!(l.all.x >= 0.0 && l.all.y >= 0.0 && l.all.right() <= sw && l.all.bottom() <= sh);
            assert!(l.tab(TABS.len() - 1).right() < l.all.right());
            for (p, all) in PAGES {
                let rows: Vec<&Row> = all.iter().collect();
                let lines = o.lines(&rows, &around(&pace));
                let (area, side) = l.split(beside(0, p));
                let mut top = 5;
                let s = list(&lines, 0, &mut top, area);
                assert_eq!((s.slots.len(), top), (all.len(), 0), "page {p} at {sw}x{sh}");
                assert!(s.slots.iter().all(|s| s.r.bottom() <= area.bottom() + 0.5 && s.r.right() <= sw));
                assert!(side.w == 0.0 || side.x > area.right() + 9.0 && side.right() <= l.all.right() + 0.5);
                for r in all {
                    assert!(width(name(r, true), ROW).max(width(r.name, ROW)) <= values(area) - area.x - 32.0, "{} is too long", r.name);
                }
            }
        }
    }

    /// Nothing that a row can be set to is cut off in the garage, the
    /// narrowest page.
    #[test]
    fn values_fit_beside_the_turntable() {
        let l = lay(scale::ROOM.x, scale::ROOM.y);
        let (area, _) = l.split(true);
        let room = area.right() - values(area) - 22.0;
        let names: Vec<&str> = DRONE_SPECS.iter().map(|d| d.name).chain(FRAME_STYLE_NAMES).chain(MOTOR_KV_NAMES).chain(wing::KV_NAMES).chain(FRAME_COL_NAMES).chain(["ONLY UNDER 250 g", "USE GARAGE DRONE"]).collect();
        for n in names {
            assert_eq!(cut(n, room, fit(n, room)), n, "{room}");
            // only the longest names of planes are smaller
            assert!(fit(n, room) == ROW || n.len() > 24, "{n}: {}", fit(n, room));
        }
    }

    #[test]
    fn a_click_meets_the_row_that_is_drawn_there() {
        let lines: Vec<Line> = (0..40).map(|i| Line { head: if i % 9 == 0 { "PART".into() } else { String::new() }, kind: if i % 2 == 0 { Kind::Set } else { Kind::Go }, value: "X".into(), ..Line::go(format!("ROW {i}")) }).collect();
        for (sw, sh) in ROOMS {
            let l = lay(sw, sh);
            let (area, _) = l.split(true);
            let mut top = 0;
            for sel in (0..40).chain((0..40).rev()) {
                let was = top;
                let s = list(&lines, sel, &mut top, area);
                assert!(s.slots.iter().any(|s| s.i == sel), "{sel} is out of sight");
                assert!(top.abs_diff(was) <= 2, "it jumps from {was} to {top}");
                for a in &s.slots {
                    assert_eq!(s.hit(&lines, Some(sel), a.r.center()), Some(Hit::Row(a.i)));
                    assert!(a.r.y >= area.y && a.r.bottom() <= area.bottom() - 20.0);
                    let less = s.hit(&lines, Some(sel), List::less(a.r, area).center());
                    assert_eq!(less, Some(if a.i == sel && sel % 2 == 0 { Hit::Less(sel) } else { Hit::Row(a.i) }));
                }
            }
            for i in 0..TABS.len() {
                assert_eq!(hit(&l, 9, l.tab(i).center()), Some(Hit::Tab(i)));
            }
            for i in 0..9 {
                assert_eq!(hit(&l, 9, l.entry(i).center()), Some(Hit::Entry(i)));
                assert!(l.entry(i).right() < l.body.x && l.entry(i).bottom() < l.body.bottom());
            }
        }
    }

    #[test]
    fn the_wheel_reaches_both_ends() {
        let lines: Vec<Line> = (0..40).map(|i| Line::go(format!("{i}"))).collect();
        let (area, _) = lay(1280.0, 720.0).split(true);
        let (mut top, mut sel) = (0, 0);
        for (dir, end) in [(2, 39), (-2, 0)] {
            for _ in 0..40 {
                sel = wheel(&lines, sel, &mut top, dir, area);
                let s = list(&lines, sel, &mut top, area);
                assert!(s.slots.iter().any(|s| s.i == sel));
            }
            let s = list(&lines, sel, &mut top, area);
            assert!(s.slots.iter().any(|s| s.i == end), "{end}");
        }
        // a short list stays, and so does the choice
        assert_eq!(wheel(&lines[..5], 3, &mut top, 1, area), 3);
    }

    #[test]
    fn a_page_knows_its_entry_and_old_hooks_find_theirs() {
        let on = |tab, sub| owner(tab, sub, true, false);
        assert_eq!([on(SOLO, MAPS), owner(SOLO, MAPS, true, true), owner(SOLO, COURSES, false, false)], ["FREESTYLE", "PLACE TO START", "RACE"]);
        assert_eq!([on(OPTIONS, KEYS), on(OPTIONS, BUTTONS), on(OPTIONS, OSD)], ["CONTROLS", "CONTROLS", "SCREEN & TEXT"]);
        assert_eq!([on(SOLO, loadout::DOGFIGHT), on(DRONE, loadout::DOGFIGHT)], ["DOGFIGHT", "DOGFIGHT LOADOUT"]);
        assert_eq!([on(CREATE, shelf::GAME), on(SOLO, shelf::DELETE), on(ONLINE, minigames::MENU)], ["MAP EDITOR", "CUSTOM GAMES", "MINI GAMES SERVER"]);
        for (t, l) in ENTRIES.iter().enumerate() {
            for (i, e) in l.iter().enumerate() {
                assert_eq!(find(t, true, e.name), i);
                if e.page > MAPS {
                    assert_eq!(on(t, e.page), e.name);
                }
            }
        }
        // the tabs and pages as they were numbered
        assert_eq!([0, 1, 2, 3, 4, 5, 99].map(|t| hook(t, 0).0), [HOME, SOLO, ONLINE, CREATE, OPTIONS, DRONE, ONLINE]);
        assert_eq!([7, 8, 9, 11, 12].map(|s| hook(4, s)), [7, 8, 9, 11, 12].map(|s| (OPTIONS, s)));
        assert_eq!([hook(4, 10), hook(4, 19), hook(3, 5), hook(4, 14)], [(DRONE, GARAGE), (OPTIONS, WORLD), (CREATE, TRACK), (OPTIONS, OSD)]);
    }

    #[test]
    fn a_controller_steps_through_the_menu() {
        let mut s = Steps::default();
        let pad = |a: [i16; 8]| Some(a);
        let far = i16::MAX;
        let none = Vec2::ZERO;
        let mut go = |raw, b, radio, stick, yaw, flies, open| s.step(raw, b, radio, stick, yaw, flies, open, 0.02);
        let rest = pad([0; 8]);
        // held when the menu comes: no press
        go(pad([0; 8]), 1, false, none, 0.0, false, false);
        assert_eq!(go(pad([0; 8]), 1, false, none, 0.0, false, true), Nav::default());
        go(rest, 0, false, none, 0.0, false, true);
        assert!(go(rest, 1, false, none, 0.0, false, true).ok && !go(rest, 1, false, none, 0.0, false, true).ok);
        go(rest, 0, false, none, 0.0, false, true);
        // the cross and the left stick, forward is up
        assert!(go(pad([0, 0, 0, 0, 0, 0, 0, far]), 0, false, none, 0.0, false, true).down);
        go(rest, 0, false, none, 0.0, false, true);
        assert!(go(pad([0, -far, 0, 0, 0, 0, 0, 0]), 0, false, none, 0.0, false, true).up);
        // held on, it goes on after a while
        let n = (0..100).filter(|_| go(pad([0, -far, 0, 0, 0, 0, 0, 0]), 0, false, none, 0.0, false, true).up).count();
        assert!((8..=14).contains(&n), "{n}");
        go(rest, 0, false, none, 0.0, false, true);
        assert!(go(rest, 1 << 5, false, none, 0.0, false, true).next);
        go(rest, 0, false, none, 0.0, false, true);
        // a stick that flies behind the menu does nothing in it
        assert_eq!(go(pad([0, -far, 0, 0, 0, 0, 0, 0]), 0, false, none, 0.0, true, true), Nav::default());
        go(rest, 0, false, none, 0.0, false, true);
        // a radio: its switches mean nothing
        assert_eq!(go(rest, 0xffff, true, none, 0.0, false, true), Nav::default());
        assert!(go(rest, 0xffff, true, vec2(0.0, 1.0), 0.0, false, true).up);
        assert!(go(rest, 0xffff, true, none, 1.0, false, true).ok);
        assert_eq!(go(None, 1, false, vec2(1.0, 1.0), 0.0, false, true), Nav::default(), "no controller");
    }
}
