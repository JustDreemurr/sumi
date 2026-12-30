use std::path::PathBuf;
use sumi_lib::chain::{
    default_profiles, estimate_chain, parse_magpie_profiles, serialize_magpie, Size2D, Step,
    KIND_BICUBIC, KIND_CAS, KIND_LANCZOS, KIND_SOFT, KIND_UPSCALE,
};

#[test]
fn parses_bundled_vn_and_steinsgate_json() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    for name in ["VN.json", "SteinsGate-4K.json"] {
        let raw = std::fs::read_to_string(root.join(name)).expect(name);
        let (profiles, errors) = parse_magpie_profiles(&raw);
        assert!(errors.is_empty(), "{name} errors: {:?}", errors);
        assert!(!profiles.is_empty(), "{name} yielded no profiles");
        let re = serialize_magpie(&profiles);
        let (profiles2, errors2) = parse_magpie_profiles(&re);
        assert!(errors2.is_empty());
        assert_eq!(profiles, profiles2);
    }
}

#[test]
fn estimate_chain_pipeline_and_size_guard() {
    let chain = vec![
        Step::new(KIND_SOFT),
        Step::new(KIND_UPSCALE),
        Step::new(KIND_LANCZOS),
        Step::new(KIND_CAS),
    ];
    let est = estimate_chain(&chain, Size2D::new(1280, 720), Size2D::new(1920, 1080));
    assert!(!est.overflow);
    assert_eq!(
        est.sizes,
        vec![
            Size2D::new(1280, 720),
            Size2D::new(1280, 720),
            Size2D::new(2560, 1440),
            Size2D::new(1920, 1080),
            Size2D::new(1920, 1080),
        ]
    );

    let mut huge = Step::new(KIND_BICUBIC);
    huge.scaling_type = 2;
    huge.x = 16000.0;
    huge.y = 16000.0;
    let est_huge = estimate_chain(&[huge], Size2D::new(1280, 720), Size2D::new(1920, 1080));
    assert!(est_huge.overflow);

    // Ensure defaults always serialize cleanly
    let defs = default_profiles();
    assert_eq!(defs.len(), 6);
}

#[test]
fn classifies_launcher_vs_game_windows_universally() {
    use sumi_lib::capture::{classify_window_role, WindowRole};

    let target_1080p = Size2D::new(1920, 1080);

    // Small Steins;Gate launcher -> Launcher
    assert_eq!(
        classify_window_role(Size2D::new(720, 480), target_1080p, 80, false, "Launcher.exe"),
        WindowRole::Launcher
    );
    // Small unnamed config window -> Launcher
    assert_eq!(
        classify_window_role(Size2D::new(800, 600), target_1080p, 80, false, "game.exe"),
        WindowRole::Launcher
    );
    // Actual 1080p game window -> Game
    assert_eq!(
        classify_window_role(Size2D::new(1920, 1080), target_1080p, 80, false, "Game.exe"),
        WindowRole::Game
    );
    // Native dialog even if large -> Launcher
    assert_eq!(
        classify_window_role(Size2D::new(1920, 1080), target_1080p, 80, true, "Game.exe"),
        WindowRole::Launcher
    );
    // Retro 1280x720 game in 1280x720 virtual screen -> Game
    assert_eq!(
        classify_window_role(
            Size2D::new(1280, 720),
            Size2D::new(1280, 720),
            80,
            false,
            "bgi.exe"
        ),
        WindowRole::Game
    );
}
