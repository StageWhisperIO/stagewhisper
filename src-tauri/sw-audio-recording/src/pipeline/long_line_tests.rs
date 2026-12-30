use super::*;

const SPEECH: f32 = 0.9;
const SILENCE: f32 = 0.0;
const CHUNKS_UNTIL_SPLIT: usize = 30_000 / 32;
const PAUSE: usize = 40;
const NEXT_LINE: usize = 50;

fn hear(speech_chunks: usize) -> Vec<PipelineEvent> {
    let mut segmenter = VadSegmenter::new(VadConfig::default());
    let mut utterance = LocalPipeline::new_utterance();
    let mut preroll = VecDeque::new();
    let mut transcribe = |audio: &[f32]| {
        let voiced = audio.iter().filter(|sample| **sample > 0.0).count();
        let loudest = audio.iter().copied().fold(0.0, f32::max);
        Some(if voiced < 5 * VAD_CHUNK_SAMPLES {
            "invented".to_string()
        } else {
            format!("line {loudest}")
        })
    };
    let first_line = std::iter::repeat_n((SPEECH, 1.0), speech_chunks);
    let next_line = std::iter::repeat_n((SPEECH, 2.0), NEXT_LINE);
    let pause = || std::iter::repeat_n((SILENCE, 0.0), PAUSE);

    first_line
        .chain(pause())
        .chain(next_line)
        .chain(pause())
        .flat_map(|(probability, loudness)| {
            let chunk = [loudness; VAD_CHUNK_SAMPLES];
            follow_speech(
                segmenter.process(probability),
                segmenter.state(),
                &mut utterance,
                &mut preroll,
                &chunk,
                &mut transcribe,
            )
        })
        .collect()
}

fn finals(events: &[PipelineEvent]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|event| match event {
            PipelineEvent::Transcript {
                text,
                is_final: true,
            } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn count(events: &[PipelineEvent], wanted: fn(&PipelineEvent) -> bool) -> usize {
    events.iter().filter(|event| wanted(event)).count()
}

#[test]
fn a_line_is_kept_wherever_its_speech_stops_around_the_forced_split() {
    for speech_chunks in CHUNKS_UNTIL_SPLIT - 40..=CHUNKS_UNTIL_SPLIT + 40 {
        let events = hear(speech_chunks);
        let finals = finals(&events);
        assert_eq!(
            finals.len(),
            2,
            "speech of {speech_chunks} chunks: {finals:?}"
        );
        assert_eq!(finals[1], "line 2");
    }
}

#[test]
fn every_line_that_starts_also_ends_once() {
    for speech_chunks in CHUNKS_UNTIL_SPLIT - 40..=CHUNKS_UNTIL_SPLIT + 40 {
        let events = hear(speech_chunks);
        assert_eq!(
            count(&events, |e| matches!(e, PipelineEvent::SpeechStart)),
            2
        );
        assert_eq!(count(&events, |e| matches!(e, PipelineEvent::SpeechEnd)), 2);
    }
}

#[test]
fn the_silence_after_the_forced_split_is_not_transcribed() {
    for speech_chunks in CHUNKS_UNTIL_SPLIT - 10..=CHUNKS_UNTIL_SPLIT {
        assert_eq!(finals(&hear(speech_chunks)), ["line 1", "line 2"]);
    }
}

#[test]
fn a_noise_too_short_to_be_speech_still_gives_no_line() {
    let events = hear(2);
    assert_eq!(finals(&events), ["line 2"]);
}
