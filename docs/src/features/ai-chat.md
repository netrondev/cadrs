# AI chat and voice

The robot button at the top of the window (AI assistants) has a **Chat** item, below
**Preferences…**. It opens a panel on the right where you talk to an AI assistant that works in
cadrs for you: it reads the document, makes features, opens tabs and takes screenshots with the
same tools an outside assistant gets over MCP. The chat needs no MCP server and opens no port.

## Choosing the AI

Preferences › AI assistants › **AI chat**:

- **Provider:** Anthropic (Claude), OpenAI, Google Gemini, Ollama, or any OpenAI-compatible
  server (LM Studio, vLLM, llama.cpp…). Ollama and OpenAI-compatible servers can run on this
  computer or another on your network: set **Server** to its address.
- **Model:** empty uses the provider's default.
- **API key:** typed once and kept in the system keyring (or, where there is none, a private file
  beside the preferences). The provider's environment variable (`ANTHROPIC_API_KEY`,
  `OPENAI_API_KEY`, `GEMINI_API_KEY`) works too. Keys are never written into `ai.ron`.
- **Ask before:** whether the assistant asks before changing the document. Deleting, importing,
  exporting and restoring a version always ask.
- **Tools:** fewer tools help small local models.
- **Local models only:** nothing is sent to a cloud provider.

The first message to a cloud provider asks you to agree to send your messages, pictures and the
parts of the document the assistant looks at.

## The panel

- The transcript shows your messages (with thumbnails of attached pictures), the answers, the
  assistant's thinking (open while it thinks, then folded) and each tool it used (folded; click to
  see what went in and came out). A tool waiting for your yes shows **Allow** and **Deny**.
- It follows new content while you are at the bottom. Scroll up and it stays put; a small
  **New activity** button then appears when more arrives, and takes you to the end.
- **Enter** sends, **Shift+Enter** starts a new line. **+** attaches files: pictures go to the
  model as pictures, text files as text. Pictures dropped on the panel or pasted with Ctrl+V are
  attached too.
- What the assistant changed in one answer is one undo step, and **Undo this turn** under the
  answer takes it all back.
- **New chat** starts over; the last conversation is kept in `ai-sessions` beside the
  preferences.

## Voice

Choose a speech-to-text service under **Voice**: OpenAI, or a Whisper server on your network
(an OpenAI-compatible `/audio/transcriptions` endpoint, such as faster-whisper-server), which
keeps your voice local.

- Click the microphone to start, and again to send what you said.
- Or hold **F9** (or the SpaceMouse button chosen in Preferences), talk, and let go.
- With a text field in focus (other than the chat's), holding F9 types what you say into that
  field instead of asking the assistant: dictation, for a comment or a feature's name.
- While you talk, voice in a shared document is muted for the others.
- Saying "stop" while the assistant works stops it.

The chat is not in the browser version.
