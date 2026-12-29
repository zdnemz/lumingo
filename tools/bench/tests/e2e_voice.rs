#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

//! The voice phase: the command it runs and what it reads out of the result
//! file.
//!
//! Nothing here starts a process: the phase needs a `tutor-cli` binary that is
//! built with `--features test-support`, and the command and the reading are
//! checked on their own.

use std::path::{Path, PathBuf};

use bench::e2e_voice::{VoiceOptions, check_exit, child_env, parse_result, voice_argv};
use bench::stub_provider::{STUB_KEY, STUB_MODEL, stub_env};

/// The result file of a run, as `tools/tutor-cli/src/results.rs` writes it.
const RESULT: &str = r#"{"kind":"run","tool":"tutor-cli","version":"0.0.0","input":"audio","backend":"fake","scenario_unit":"a1-u01","scenario_activity":"a11-roleplay-classmate","feedback_mode":"fluency","provider_host":"127.0.0.1","provider_model":"soak-stub","provider_protocol":"openai_chat","turns_planned":2,"end_silence_ms":600,"stt":{"id":"fake-stt","version":"test","model_checksum":null},"tts":{"id":"fake-tts","version":"test","model_checksum":null},"warning":"fake devices and fake speech engines: these numbers say nothing about real speech"}
{"kind":"turn","input":"audio","outcome":"replied","turn":1,"endpointing_wait_ms":608.0,"stt_finalise_ms":700.0,"llm_first_sentence_ms":900.0,"tts_first_sentence_ms":300.0,"output_start_ms":50.0,"sum_ms":2558.0,"complete":true}
{"kind":"turn","input":"audio","outcome":"provider_unavailable","turn":2,"endpointing_wait_ms":null,"stt_finalise_ms":null,"llm_first_sentence_ms":null,"tts_first_sentence_ms":null,"output_start_ms":null,"sum_ms":0.0,"complete":false}
{"kind":"summary","ended":"completed","turns_planned":2,"turns_ended":2,"latency":{"turns":2,"complete_turns":1,"endpointing_wait":{"count":1,"p50_ms":608.0,"p95_ms":608.0},"stt_finalise":{"count":1,"p50_ms":700.0,"p95_ms":700.0},"llm_first_sentence":{"count":1,"p50_ms":900.0,"p95_ms":900.0},"tts_first_sentence":{"count":1,"p50_ms":300.0,"p95_ms":300.0},"output_start":{"count":1,"p50_ms":50.0,"p95_ms":50.0},"sum":{"count":1,"p50_ms":2558.0,"p95_ms":2558.0}},"frames_dropped":3,"inbox_dropped":0,"utterances_dropped":1,"recorder_dropped":0}
"#;

/// The options of a voice phase.
fn options() -> VoiceOptions {
    VoiceOptions {
        voice_bin: PathBuf::from("/opt/lumingo/tutor-cli"),
        script: PathBuf::from("/opt/lumingo/script.txt"),
        turns: 3,
        data_dir: PathBuf::from("/var/tmp/lumingo-e2e/run/voice"),
        out: PathBuf::from("/var/tmp/lumingo-e2e/run/voice/result.jsonl"),
    }
}

/// The argument after a flag.
fn value_of<'a>(argv: &'a [String], flag: &str) -> Option<&'a str> {
    let at = argv.iter().position(|argument| argument == flag)?;
    argv.get(at + 1).map(String::as_str)
}

#[test]
fn the_command_runs_the_fake_backend_with_the_script_the_turns_and_its_own_folders() {
    let argv: Vec<String> = voice_argv(&options())
        .iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    assert_eq!(argv[0], "/opt/lumingo/tutor-cli");
    assert_eq!(argv[1], "chat");
    // The fake backend: no device and no speech engine is needed.
    assert_eq!(value_of(&argv, "--backend"), Some("fake"));
    // The provider of the environment, so a saved profile is never used.
    assert_eq!(value_of(&argv, "--provider"), Some("env"));
    // The script of the fixture and the number of turns.
    assert_eq!(value_of(&argv, "--script"), Some("/opt/lumingo/script.txt"));
    assert_eq!(value_of(&argv, "--turns"), Some("3"));
    // The run's own folders: the child's data directory and its result file.
    assert_eq!(
        value_of(&argv, "--data-dir"),
        Some("/var/tmp/lumingo-e2e/run/voice")
    );
    assert_eq!(
        value_of(&argv, "--out"),
        Some("/var/tmp/lumingo-e2e/run/voice/result.jsonl")
    );
    // The learner speaks first, so every turn of the run is a spoken turn.
    assert!(argv.iter().any(|argument| argument == "--learner-first"));
    // The scenario the voice loop plays.
    let scenario = value_of(&argv, "--scenario").expect("a scenario");
    assert!(
        Path::new(scenario).ends_with("curriculum/examples/a1-u01.example.json"),
        "{scenario}"
    );
    // Every flag stands alone: no flag is given without its value.
    for flag in [
        "--backend",
        "--provider",
        "--script",
        "--turns",
        "--out",
        "--data-dir",
        "--scenario",
    ] {
        assert!(value_of(&argv, flag).is_some(), "{flag} has no value");
    }
}

#[test]
fn the_child_gets_the_stub_settings_and_none_of_the_owners() {
    let inherited = vec![
        ("HOME".to_owned(), "/home/owner".to_owned()),
        ("PATH".to_owned(), "/usr/bin".to_owned()),
        ("TUTOR_LLM_API_KEY".to_owned(), "owner-key".to_owned()),
        (
            "TUTOR_LLM_BASE_URL".to_owned(),
            "https://api.owner.test".to_owned(),
        ),
        ("TUTOR_STT_MODEL".to_owned(), "owner-model".to_owned()),
        ("TUTOR_VOICE_PROVIDER".to_owned(), "owner".to_owned()),
    ];
    let stub = stub_env(1234);
    let environment = child_env(&inherited, &stub);

    // The four settings of the stub are given to the child.
    let names: Vec<&str> = environment
        .set
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "TUTOR_LLM_PROTOCOL",
            "TUTOR_LLM_BASE_URL",
            "TUTOR_LLM_MODEL",
            "TUTOR_LLM_API_KEY",
        ]
    );
    let value = |name: &str| -> String {
        environment
            .set
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
            .unwrap_or_default()
    };
    assert_eq!(value("TUTOR_LLM_BASE_URL"), "http://127.0.0.1:1234");
    assert_eq!(value("TUTOR_LLM_MODEL"), STUB_MODEL);
    assert_eq!(value("TUTOR_LLM_API_KEY"), STUB_KEY);

    // The owner's settings that the stub does not use are taken away, and the
    // owner's key is overwritten rather than removed.
    assert!(environment.removed.contains(&"TUTOR_STT_MODEL".to_owned()));
    assert!(
        environment
            .removed
            .contains(&"TUTOR_VOICE_PROVIDER".to_owned())
    );
    assert!(
        !environment
            .removed
            .contains(&"TUTOR_LLM_API_KEY".to_owned())
    );
    assert!(
        !environment
            .removed
            .contains(&"TUTOR_LLM_BASE_URL".to_owned())
    );
    // The rest of the environment is left alone.
    assert!(!environment.removed.contains(&"HOME".to_owned()));
    assert!(!environment.removed.contains(&"PATH".to_owned()));
}

#[test]
fn the_result_file_gives_the_parts_the_counts_and_the_engines() {
    let measurement = parse_result(RESULT).expect("the result file is read");

    // The run line.
    assert_eq!(measurement.backend, "fake");
    assert_eq!(measurement.turns_planned, 2);
    assert_eq!(
        measurement.warning.as_deref(),
        Some("fake devices and fake speech engines: these numbers say nothing about real speech")
    );
    let stt = measurement.stt.clone().expect("an stt engine");
    assert_eq!(stt.id, "fake-stt");
    assert_eq!(stt.version, "test");
    assert_eq!(stt.model_checksum, None);
    let tts = measurement.tts.clone().expect("a tts engine");
    assert_eq!(tts.id, "fake-tts");

    // The summary line.
    assert_eq!(measurement.ended, "completed");
    assert_eq!(measurement.turns_ended, 2);
    assert_eq!(measurement.frames_dropped, 3);
    assert_eq!(measurement.inbox_dropped, 0);
    assert_eq!(measurement.utterances_dropped, 1);
    assert_eq!(measurement.recorder_dropped, 0);

    // The turns.
    assert_eq!(measurement.turns.len(), 2);
    assert_eq!(measurement.complete_turns, 1);
    assert_eq!(measurement.turn_failures, 1);
    let first = &measurement.turns[0];
    assert_eq!(first.turn, 1);
    assert_eq!(first.input, "audio");
    assert_eq!(first.outcome, "replied");
    assert_eq!(first.endpointing_wait_ms, Some(608.0));
    assert_eq!(first.stt_finalise_ms, Some(700.0));
    assert_eq!(first.llm_first_sentence_ms, Some(900.0));
    assert_eq!(first.tts_first_sentence_ms, Some(300.0));
    assert_eq!(first.output_start_ms, Some(50.0));
    assert_eq!(first.sum_ms, 2558.0);
    assert!(first.complete);
    // The parts add up to the sum of the turn.
    let parts = [
        first.endpointing_wait_ms,
        first.stt_finalise_ms,
        first.llm_first_sentence_ms,
        first.tts_first_sentence_ms,
        first.output_start_ms,
    ]
    .into_iter()
    .flatten()
    .sum::<f64>();
    assert!((parts - first.sum_ms).abs() < 0.01);

    // A turn that did not happen has no part.
    let second = &measurement.turns[1];
    assert_eq!(second.turn, 2);
    assert_eq!(second.outcome, "provider_unavailable");
    assert_eq!(second.endpointing_wait_ms, None);
    assert_eq!(second.stt_finalise_ms, None);
    assert_eq!(second.llm_first_sentence_ms, None);
    assert_eq!(second.tts_first_sentence_ms, None);
    assert_eq!(second.output_start_ms, None);
    assert_eq!(second.sum_ms, 0.0);
    assert!(!second.complete);
}

#[test]
fn a_result_file_without_a_summary_is_refused() {
    let head = RESULT.lines().take(2).collect::<Vec<&str>>().join("\n");
    let error = parse_result(&head).expect_err("a file without a summary is refused");
    assert!(error.to_string().contains("summary"), "{error}");
    let broken = parse_result("{\"kind\":\"turn\"}").expect_err("a broken line is refused");
    assert!(broken.to_string().contains("line 1"), "{broken}");
}

#[test]
fn a_result_file_without_a_turn_line_is_refused() {
    // The summary line is written even for a run that recorded no turn, so the
    // file is well formed and still says that nothing was measured.
    let run_line = RESULT.lines().next().expect("a run line");
    let summary_line = RESULT.lines().last().expect("a summary line");
    let file = format!("{run_line}\n{summary_line}\n");
    let error = parse_result(&file).expect_err("a run without a turn is refused");
    assert!(error.to_string().contains("no turn"), "{error}");
}

#[test]
fn a_child_that_failed_makes_the_phase_fail() {
    // A child that ended cleanly is not a failure.
    assert!(check_exit(0, "").is_ok());
    // A child that failed is, whatever it left behind.
    let error = check_exit(3, "provider unavailable").expect_err("a failed child is a failure");
    assert!(error.to_string().contains("3"), "{error}");
    assert!(error.to_string().contains("voice phase"), "{error}");
    assert!(
        error.to_string().contains("provider unavailable"),
        "{error}"
    );
}
