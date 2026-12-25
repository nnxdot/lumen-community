// Round 26 (lane newthread, Sam's 6): her starred models and agents, kept with the settings (`Settings.favourites`,
// lumen-proto `favourites.rs`), so every device connected to the computer has the same stars. In her order, the newest
// last; `settings.set` with `favourites` replaces the whole list. An engine that keeps them says `favourites` in its
// features.

export interface FavouriteModel {
  agent: string;
  model: string;
}
export interface Favourites {
  models?: FavouriteModel[];
  agents?: string[];
}
