//! Speech to text through an OpenAI-compatible `/audio/transcriptions` endpoint: OpenAI's own,
//! or a server on the local network (faster-whisper-server, speaches, whisper.cpp's server).

use crate::config::SttConfig;

/// Sends a WAV recording and gives the words heard.
pub async fn transcribe(
    config: &SttConfig,
    key: Option<String>,
    wav: Vec<u8>,
) -> Result<String, String> {
    let client = crate::model::http_client()?;
    let url = format!("{}audio/transcriptions", with_slash(config.base_url()));
    let file = reqwest::multipart::Part::bytes(wav)
        .file_name("speech.wav")
        .mime_str("audio/wav")
        .map_err(|e| e.to_string())?;
    let mut form = reqwest::multipart::Form::new()
        .part("file", file)
        .text("model", config.model().to_string())
        .text("response_format", "json");
    let language = config.language.trim();
    if !language.is_empty() {
        form = form.text("language", language.to_string());
    }
    let mut req = client.post(url).multipart(form);
    if let Some(k) = key.filter(|k| !k.is_empty()) {
        req = req.bearer_auth(k);
    }
    let res = req.send().await.map_err(|e| e.to_string())?;
    let status = res.status();
    let body = res.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("{status}: {}", body.trim()));
    }
    parse_text(&body)
}

fn with_slash(url: &str) -> String {
    let url = url.trim();
    if url.ends_with('/') {
        url.to_string()
    } else {
        format!("{url}/")
    }
}

/// The text of a transcription answer (`{"text": "…"}`).
fn parse_text(body: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    v.get("text")
        .and_then(|t| t.as_str())
        .map(|t| t.trim().to_string())
        .ok_or_else(|| format!("no text in the answer: {body}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_text_is_trimmed() {
        assert_eq!(
            parse_text(r#"{"text":" make it 40 millimetres "}"#).unwrap(),
            "make it 40 millimetres"
        );
        assert!(parse_text(r#"{"error":"x"}"#).is_err());
    }

    /// A transcription service on loopback that checks the form and answers.
    #[test]
    fn a_recording_is_posted_as_a_form_and_the_text_comes_back() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            s.set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let mut req = Vec::new();
            let mut buf = [0u8; 4096];
            // Read until the multipart body's closing boundary (bounded by the timeout).
            while let Ok(n) = s.read(&mut buf) {
                if n == 0 {
                    break;
                }
                req.extend_from_slice(&buf[..n]);
                if req.windows(4).any(|w| w == b"--\r\n") {
                    break;
                }
            }
            let text = String::from_utf8_lossy(&req).to_string();
            let body = r#"{"text":"hello"}"#;
            write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            text
        });
        let config = SttConfig {
            kind: crate::config::SttKind::OpenAiCompatible,
            base_url: format!("http://127.0.0.1:{port}/v1"),
            model: "tiny".into(),
            language: "en".into(),
            ..SttConfig::default()
        };
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let wav = crate::audio::wav(&[0.0; 160], crate::audio::SPEECH_RATE);
        let text = rt
            .block_on(transcribe(&config, Some("k".into()), wav))
            .unwrap();
        assert_eq!(text, "hello");
        let req = server.join().unwrap();
        assert!(req.starts_with("POST /v1/audio/transcriptions"));
        assert!(req.contains("authorization: Bearer k") || req.contains("Authorization: Bearer k"));
        assert!(req.contains("name=\"model\"\r\n\r\ntiny"));
        assert!(req.contains("name=\"language\"\r\n\r\nen"));
    }
}
