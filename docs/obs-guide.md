# Show the overlay in OBS

With this setup, viewers see the game and the overlay, hear both, and get nothing else from your computer. That stays so when you switch to another window with Alt+Tab. It takes about five minutes, and you only do it once.

A **Game Capture** alone isn't enough, because it only takes the picture of the game. A **Display Capture** shows the overlay, but also your desktop, your messages and everything else on that screen.

- [Set up the picture](#set-up-the-picture)
- [Set up the sound](#set-up-the-sound)
- [Add your web pages](#add-your-web-pages), for example the song that is playing
- [Check it before you go live](#check-it-before-you-go-live)
- [If something doesn't work](#if-something-doesnt-work)

The names are those of OBS 33 in English. Older versions may call some of them differently.

## Set up the picture

1. Start the game and the overlay. Open the overlay's settings with <kbd>Shift</kbd> + <kbd>F1</kbd>.
2. In the **Settings** tab, switch on **Show the overlay in OBS** and click **Copy link**. The link is `http://127.0.0.1:28714/`.
3. In OBS, add a new scene, for example "Game + overlay". Your other scenes stay as they are.
4. Under **Sources**, click **+** and add a **Game Capture**. Set its mode to **Capture specific window** and choose Dead by Daylight.
5. Click **+** again and add a **Browser** source:
   - **URL:** paste the link.
   - **Width** and **Height:** the size of your picture in OBS, such as 1920 and 1080. You find it in the settings of OBS under **Video**, as **Base (Canvas) Resolution**.
   - **Control audio via OBS:** tick it.
   - Leave the rest as it is, and click **OK**.
6. In the list, the browser source has to be above the game capture. Drag it there if it isn't.

Go back to the game and open the map with <kbd>M</kbd>. It shows in OBS at the same place as on your screen. So do the perk timers, the crosshair, the streaks and the 1v1 timer.

Viewers never see the settings. While you have them open, the stream keeps showing the overlay as it was before.

## Set up the sound

OBS usually takes the sound of the whole computer, as **Desktop Audio**. Viewers then also hear your calls, your browser and every notification. To leave them out:

1. Click **+** under **Sources** and add an **Application Audio Capture**. Choose Dead by Daylight as its window.
2. In the **Audio Mixer**, click the speaker below **Desktop Audio** to mute it.

What your web pages play, such as music, already comes through the browser source. Each sound has its own volume in the mixer.

- **Other scenes.** Desktop Audio belongs to all your scenes. If another one needs it, unmute it there, or give that scene an Application Audio Capture too.
- **Microphone.** It isn't changed by this.
- **Alt+Tab.** The game can mute itself while you are in another window. Viewers don't hear it then either, but your music goes on.

## Add your web pages

Pages from the overlay's [**Web** tab](guide.md#web-pages) aren't part of the link, so each one needs a source of its own. You only need this if you added one.

1. Click **+** under **Sources** and add a **Window Capture**.
2. Set it up like this:
   - **Window:** "DBD Overlay web page 1". The second page has the number 2, and so on.
   - **Capture Method:** **Modern (WGC)**. Older versions call it "Windows 10 (1903 and up)".
   - **Window Match Priority:** **Window title must match**. Otherwise OBS may choose another window when this one is missing.
   - **Capture Audio:** leave it off. It stays silent for these pages.
   - **Capture Cursor:** switch it off.
3. Click **OK**, and drag the page to its place in the picture.

If you move the page in the overlay later, move it in OBS too.

While the switch for OBS is on, your pages stay open behind all your windows when you leave the game. OBS can't show them otherwise.

Viewers see everything that is on the page, so don't add one that shows something private.

## Check it before you go live

1. Click **Start Recording** in OBS.
2. In the game, open the map and start a timer. If you have music in the overlay, play it.
3. Switch to another window with Alt+Tab for a few seconds, then go back.
4. Stop the recording and watch it.

You should only see the game and the overlay, and only hear the game and your pages.

## If something doesn't work

**The overlay is missing.** Start the overlay before OBS. If OBS was first, select the browser source and click **Refresh**. Also check that **Show the overlay in OBS** is still on, and that the source is above the game capture.

**The overlay is too small, or not at its place.** Set the width and height of the browser source to the size of your picture in OBS. Then right-click the source and choose **Transform**, **Reset Transform**.

**You hear your music twice.** Tick **Control audio via OBS** in the properties of the browser source.

**Viewers hear your music or the game twice.** Mute **Desktop Audio**.

**Viewers don't hear the game.** Go back to the game, because it can be silent in the background. If that doesn't help, open the properties of the Application Audio Capture and choose the game again.

**A timer shows the wrong time in OBS.** The browser source was loaded while the timer was already running. The next start of the timer is right again. For the same reason, leave **Refresh browser when scene becomes active** off.

**The web page is missing in the list of windows.** Switch on **Show the overlay in OBS**, go to the game once, and open the list again.

**The settings say that another program uses this address.** Close that program, then switch **Show the overlay in OBS** off and on again.

The link only works on your own computer, and only while the switch is on. Nobody else can open it, and it doesn't tell OBS the links of your web pages.
