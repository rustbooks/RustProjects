//! Background gradients: pass as `class:` to any element. Keep full class names so Tailwind finds them.
pub const OCEAN: &str = "bg-linear-to-br from-blue-600 to-indigo-600 text-white";
pub const EMERALD: &str = "bg-linear-to-r from-emerald-600 to-teal-700 text-white";
pub const SUNSET: &str = "bg-linear-to-br from-orange-700 via-rose-600 to-purple-700 text-white";
pub const NIGHT: &str = "bg-linear-to-b from-slate-900 via-indigo-950 to-blue-900 text-white";
pub const ANGLE: &str = "bg-linear-45 from-fuchsia-700 to-cyan-700 text-white";
pub const RADIAL: &str = "bg-radial-[at_top_left] from-sky-600 to-slate-900 text-white";
pub const CONIC: &str = "bg-conic-180 from-indigo-700 via-violet-600 to-indigo-700 text-white";
pub const PASTEL: &str = "bg-linear-to-r from-pink-100 via-purple-100 to-indigo-100 text-slate-900";
pub const ALL: [(&str, &str); 8] = [("Ocean", OCEAN), ("Emerald", EMERALD), ("Sunset", SUNSET), ("Night", NIGHT), ("Angle", ANGLE), ("Radial", RADIAL), ("Conic", CONIC), ("Pastel", PASTEL)];
