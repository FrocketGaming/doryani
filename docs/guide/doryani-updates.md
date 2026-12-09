# Doryani updates

The desktop app can find a new Doryani and install it, so you don't have to go to the Releases page and run a new installer by hand. It works from the version after 0.1.5; an older Doryani needs that one installer run by hand.

- **When it starts, it only checks.** A few seconds after start Doryani asks GitHub whether a newer release is published. If there is one, the message line says **Doryani 0.2.0 is out.** with a **What's new** button, and the tab bar keeps a flag beside the "Passive tree" label. Nothing downloads, and nothing shows if you're offline.
- **What's new** opens the **Doryani and game data** panel (also opened by clicking the "Passive tree" label). Its Doryani section shows the new version, the version you have, and the release's notes, as plain text (list items start with a dot; formatting marks and link addresses are left out). The **release page** link under them opens the release on GitHub in your browser, with the notes' links and pictures. **Check now** asks on the spot; when there's nothing newer, its answer ends with the time you asked ("Checked at 3:30 PM."), or says "Checked when Doryani started." after the check at start.
- **Update and restart** downloads the new installer, checks that it is signed with Doryani's own key, installs it and opens Doryani again. A download that doesn't match the signature is not run, and nothing changes. Your builds are saved as you go, so nothing is lost when Doryani closes to install.
- **Only published releases are offered.** A release being prepared (a draft on GitHub) is never offered.
- **Settings:** turn off **Check for a newer Doryani when it starts** in the panel if you'd rather not be asked. **Don't flag Doryani 0.2.0** stops the flag for that version; a newer one is flagged again.
- **What is contacted:** GitHub only: the release's `latest.json` and its notes, then the installer when you click Update.
