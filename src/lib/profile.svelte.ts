import { api } from "./api";
import type { Profile, ProfileForm } from "./types";

/** The most games and goals a profile can show. The same number is in Rust. */
export const PLACES = 6;

/** The user's profile. It never leaves this computer. */
class ProfileStore {
  data = $state<Profile>({
    name: "",
    bio: "",
    avatar: null,
    banner: null,
    games: [],
    showcase: [],
  });
  editing = $state(false);
  #saves = 0;

  async load() {
    const saves = this.#saves;
    const data = await api.getProfile();
    // Saved in the meantime, so this is already old.
    if (saves === this.#saves) this.data = data;
  }

  async save(form: ProfileForm) {
    this.#saves++;
    this.data = await api.saveProfile(form);
    this.#saves++;
  }
}

export const profile = new ProfileStore();
