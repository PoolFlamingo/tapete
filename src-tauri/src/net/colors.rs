//! Los colores de los asientos en red (los mismos que `COLORES_JUGADOR` de
//! la pantalla, `features/mesa/colores.ts`).

const COLORS: [&str; 10] = [
    "#e11d48", "#2563eb", "#16a34a", "#ca8a04", "#9333ea", "#0891b2", "#ea580c", "#db2777",
    "#4f46e5", "#65a30d",
];

pub fn for_seat(i: usize) -> String {
    COLORS[i % COLORS.len()].to_string()
}
