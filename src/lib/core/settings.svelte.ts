import { defaultSettings, normalizeSettings, type SettingsData } from "./theme";

/** The user's settings. Lives in the main window; pop-outs read a mirror through `hub`. Saved with the session. */
class Settings {
  data = $state<SettingsData>(defaultSettings());

  restore(saved: unknown) {
    this.data = normalizeSettings(saved);
  }

  snapshot(): SettingsData {
    return $state.snapshot(this.data);
  }

  update(patch: Partial<SettingsData>) {
    this.data = normalizeSettings({ ...this.snapshot(), ...patch });
  }
}

export const settings = new Settings();
