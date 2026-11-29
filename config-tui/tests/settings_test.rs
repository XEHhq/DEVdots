use devdots_config_tui::app::Settings;
use devdots_config_tui::theme::Theme;

#[test]
fn default_settings_serialize_and_deserialize() {
    let s = Settings::default();
    let toml = toml::to_string(&s).unwrap();
    let back: Settings = toml::from_str(&toml).unwrap();
    assert_eq!(s, back);
}

#[test]
fn default_settings_have_sensible_values() {
    let s = Settings::default();
    assert_eq!(s.wallpaper.fill_mode, "fill");
    assert_eq!(s.wallpaper.transition_type, "grow");
    assert_eq!(s.wallpaper.transition_duration, 1);
    assert!(s.animations.enabled);
    assert_eq!(s.animations.speed, "normal");
    assert_eq!(s.ui.font_size, 10);
    assert!((s.ui.opacity - 0.90).abs() < std::f32::EPSILON);
    assert!(s.cache_daemon.enabled);
}

#[test]
fn theme_falls_back_to_dark_default_when_env_missing() {
    std::env::remove_var("XDG_CONFIG_HOME");
    let theme = Theme::current();
    assert!(!theme.background.is_empty());
    assert!(!theme.foreground.is_empty());
    assert!(!theme.color1.is_empty());
}
