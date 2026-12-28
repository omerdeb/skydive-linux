# Security and privacy

**What leaves the computer.** Your request, a picture of the screen you work on, the names of the buttons in the front window and the titles of the open windows go to the provider you chose, and only when a request needs the model. Voice is written down on this computer unless you choose to send it as sound. Nothing else is sent, and there is no telemetry.

**The open microphone.** Once called, Skydive listens until you close it: the cloud stays on the screen all that time. Listening for its name is off unless you turn it on, and then the microphone is always open. What is heard is written down on this computer. While the cloud is open, words that sound like a request go to your provider, which can also be something said to somebody else in the room. Sending and paying can be confirmed aloud only with its name (“Skydive, confirm”), and deleting, passwords, system settings and terminal commands only with a click.

**Passwords.** In the window in front, a field that its program marks as a password, or that has a name like "Password", "PIN" or "API key", is blacked out in the picture, and Skydive does not type in it. Where the desktop does not tell where the field is (GNOME, labwc), the whole picture is blacked out until it is gone. Not recognised: a field its program says nothing of, a program that tells nothing about its window, and passwords in windows behind the one in front. Close or cover those before you ask for something. While the system asks for a password or the screen is locked, Skydive neither looks nor acts.

**Commands.** A terminal command always needs your click, in every mode, and the command itself is what you see. Deleting, sending, paying and sharing are asked about by default. This goes by the words of the button and of the model, so it can miss one: watch what it does where a mistake costs something. No answer in a minute is a no.

**What is on the screen.** A page can contain text written to mislead a model. The model is told to treat it as information only, which lowers the risk and does not remove it.

**The person.** With access to `/dev/input`, Skydive learns that a key or a button was pressed while it works, not which one, apart from `Esc`. Nothing is stored.

**Keys.** API keys are kept in the Secret Service keyring. Without one they are kept in `~/.config/skydive-linux/config.toml`, readable only by you.

**ChatGPT.** Signing in happens in your browser, on the page of OpenAI: Skydive never sees your password. It gets a token that can use your plan and read your name and e-mail, not your conversations. The token is kept in the keyring and goes only to OpenAI. Sign out in Settings, or remove the app in the settings of ChatGPT.

**Programs of other plans.** Claude Code, Copilot, Kimi and the others run as you installed them, with your own sign-in: Skydive does not read their passwords or tokens. What they want done on the desktop goes through Skydive, with the same questions and the same stop. Their own tools for files and the terminal are switched off in Claude Code and OpenCode. The others are refused whenever they ask to use one; what such a program does without asking cannot be stopped from here, so it runs in an empty folder. What they send and keep follows their own terms.

Please report problems privately, through the security page of the repository, without real credentials or personal screenshots.
