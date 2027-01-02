//! Plays whole matches to the overlay, without the game and without Windows.
//! Some are drawn here. Recordings of the real game aren't part of the project,
//! see CONTRIBUTING.md.

use crate::{
    crosshair::Killer,
    ending,
    layout::Rect,
    lobby,
    look::{Looks, Observer, Screen},
    maps,
    overlay::tests::{App, GAME, SCREEN},
    pages::tests::page,
    reader::{Line, Sighting, Spot},
    settings::Settings,
    timers::FreePlace,
    title,
    visible::{AutoOpen, Show},
};
use std::{
    cell::{Cell, RefCell},
    env,
    fs::{self, File},
    io::BufReader,
    path::Path,
    thread,
    time::Duration,
};

/// What the game shows for a while.
struct Scene {
    /// BGRA pixels of the whole game.
    pixels: Vec<u8>,
    width: usize,
    height: usize,
    /// What Windows reads in the match details.
    details: Vec<Line>,
}

impl Scene {
    /// A scene without anything to find: `gray` with a texture, so it isn't
    /// taken for a black bar.
    fn new(gray: u8) -> Self {
        let (width, height) = (1920, 1080);
        let texture = |i: usize| gray + (i / width / 8 + i % width / 8) as u8 % 2 * 20;
        let pixels = (0..width * height).flat_map(|i| [texture(i); 4]);
        Self {
            pixels: pixels.collect(),
            width,
            height,
            details: vec![],
        }
    }

    /// Makes the lowest rows black, as the game does at the start of a match.
    fn with_bar(mut self) -> Self {
        let start = (self.height - 131) * self.width * 4;
        self.pixels[start..].fill(0);
        self
    }

    /// Adds a prepared picture, which is dark on white, as white on the scene.
    fn with(mut self, prepared: &[u8], width: usize, left: usize, top: usize) -> Self {
        for (y, row) in prepared.chunks_exact(width).enumerate() {
            let start = ((top + y) * self.width + left) * 4;
            let below = self.pixels[start..].as_chunks_mut::<4>().0;
            for (pixel, dark) in below.iter_mut().zip(row) {
                pixel.iter_mut().for_each(|c| *c = (*c).max(255 - dark));
            }
        }
        self
    }

    fn title(name: &str) -> Self {
        let title = title::tests::picture(name, title::USUAL_WIDTH, 0, 1.0);
        Self::new(90)
            .with_bar()
            .with(&title, title::USUAL_WIDTH, 0, 1080 - 378)
    }

    fn details(text: &str) -> Self {
        let line = title::tests::picture(text, 1300, 0, 0.7);
        let area = Rect {
            x: 200,
            y: 150,
            width: 900,
            height: 40,
        };
        let mut scene = Self::new(40).with(&line, 1300, 420, 1060 - 378);
        scene.details = Line::new(text.to_owned(), &[area]).into_iter().collect();
        scene
    }

    fn score(button: &str) -> Self {
        let button = ending::tests::picture(button, 300, 0, 1.0);
        let corner = ending::tests::corner(300, 0, 1.0);
        let scene = Self::new(30).with(&button, 300, 1920 - 300, 1080 - 100);
        scene.with(&corner, 300, 0, 1080 - 160)
    }

    /// The lobby while the game looks for a match, with what is below the button.
    fn lobby(name: &str) -> Self {
        let width = lobby::USUAL_WIDTH as usize;
        let name = lobby::tests::picture(name, width, 0, 1.0);
        Self::new(60).with(&name, width, 1920 - 522, 1080 - 66)
    }

    /// Reads a picture, and what Windows read in it from a text file beside it.
    fn load(file: &Path) -> Self {
        let decoder = png::Decoder::new(BufReader::new(File::open(file).unwrap()));
        let mut reader = decoder.read_info().unwrap();
        let mut rgb = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut rgb).unwrap();
        let kind = (info.color_type, info.bit_depth);
        let expected = (png::ColorType::Rgb, png::BitDepth::Eight);
        assert_eq!(kind, expected, "{}", file.display());
        let pixels = rgb.as_chunks::<3>().0.iter();
        let text = fs::read_to_string(file.with_extension("txt")).unwrap_or_default();
        let lines = text.lines().zip(0..).filter_map(|(line, number)| {
            let area = Rect {
                x: 200,
                y: 150 + number * 60,
                width: 900,
                height: 40,
            };
            Line::new(line.to_owned(), &[area])
        });
        Self {
            pixels: pixels.flat_map(|[r, g, b]| [*b, *g, *r, 255]).collect(),
            width: info.width as usize,
            height: info.height as usize,
            details: lines.collect(),
        }
    }

    /// Averages the pixels, as Windows does when it makes a picture smaller.
    fn average(&self, columns: (usize, usize), rows: (usize, usize)) -> [u8; 4] {
        let mut sum = [0; 4];
        for y in rows.0..rows.1 {
            let row =
                &self.pixels[(y * self.width + columns.0) * 4..][..(columns.1 - columns.0) * 4];
            for pixel in row.as_chunks::<4>().0 {
                (0..4).for_each(|c| sum[c] += usize::from(pixel[c]));
            }
        }
        let count = (columns.1 - columns.0) * (rows.1 - rows.0);
        sum.map(|sum| (sum / count) as u8)
    }
}

/// A scene as the screen that the overlay looks at.
struct Shown<'a> {
    scene: Option<&'a Scene>,
    /// Where the game is on the screen.
    game: Rect,
    /// The last place that a picture was taken of.
    spot: Cell<Option<Spot>>,
}

impl Screen for Shown<'_> {
    fn game(&self) -> Option<Rect> {
        self.scene.map(|_| self.game)
    }

    fn picture(&self, spot: Spot, area: Rect) -> Option<(Vec<u8>, usize)> {
        let scene = self.scene?;
        self.spot.set(Some(spot));
        let (width, height) = (spot.read_width(area), spot.read_height());
        // From a pixel of the picture to those of the scene, which can have
        // another size than the screen.
        let place = |i: i32, count: i32, start: i32, length: i32, whole: i32, size: usize| {
            let at = |i: i32| {
                let place = i64::from(start * count + i * length) * size as i64;
                (place / i64::from(count * whole)) as usize
            };
            (at(i), at(i + 1).max(at(i) + 1))
        };
        let columns: Vec<_> = (0..width)
            .map(|x| place(x, width, area.x, area.width, self.game.width, scene.width))
            .collect();
        let rows = (0..height).map(|y| {
            place(
                y,
                height,
                area.y,
                area.height,
                self.game.height,
                scene.height,
            )
        });
        let pixels = rows.flat_map(|row| columns.iter().map(move |column| (*column, row)));
        let picture = pixels.flat_map(|(column, row)| scene.average(column, row));
        Some((picture.collect(), width as usize))
    }

    fn read(&self, _: &[u8], _: usize) -> Vec<Vec<Line>> {
        let details = self.spot.get() == Some(Spot::Details);
        let lines = self.scene.filter(|_| details).map(|s| s.details.clone());
        lines.into_iter().collect()
    }
}

/// The app while matches are played to it.
struct Player {
    game: Rect,
    app: RefCell<App>,
    looks: Looks,
}

impl Observer for RefCell<App> {
    fn looking(&self) {
        self.borrow_mut().see_active(GAME);
    }

    fn uncovered(&self, area: Rect) -> Rect {
        self.borrow().overlay.uncovered(area)
    }

    fn wants(&self, spot: Spot, area: Rect) -> bool {
        self.borrow_mut().overlay.wants_reading(spot, area)
    }

    fn found(&self, spot: Spot, map: &'static str) -> Sighting {
        self.borrow_mut().see(spot, map)
    }

    fn missed(&self) {
        self.borrow_mut().miss_map();
    }

    fn over(&self) {
        self.borrow_mut().end_match();
    }

    fn chose(&self, killer: &'static str) -> Sighting {
        self.borrow_mut().see_killer(killer)
    }
}

impl Player {
    fn new(change: impl FnOnce(&mut Settings)) -> Self {
        Self {
            game: SCREEN.0,
            app: RefCell::new(App::new(change)),
            looks: Looks::default(),
        }
    }

    /// Plays on a 16:9 screen with this many lines.
    fn on_screen(mut self, height: i32) -> Self {
        let width = height * 16 / 9;
        self.game = Rect {
            width,
            height,
            ..self.game
        };
        self.app.get_mut().change_screen(width, height, 1.0);
        self
    }

    /// Shows a scene, or another program, for some seconds. Returns the map that
    /// the overlay then has, with a question mark if it may be an old one.
    fn show(&mut self, scene: Option<&Scene>, seconds: u64) -> String {
        let screen = Shown {
            scene,
            game: self.game,
            spot: Cell::new(None),
        };
        let end = self.app.borrow().now + Duration::from_secs(seconds);
        while self.app.borrow().now < end {
            let now = self.app.borrow().now;
            let pause = self.looks.look(&screen, &self.app, now);
            self.app.borrow_mut().wait(pause.as_millis() as u64);
        }
        match self.app.borrow().chosen() {
            (None, _) => "-".to_owned(),
            (Some(map), false) => map,
            (Some(map), true) => map + "?",
        }
    }
}

/// The name of a map in the language with this number.
fn name(map: &str, language: usize) -> &'static str {
    let maps = maps::realms().iter().flat_map(|realm| &realm.maps);
    let map = maps.into_iter().find(|other| other.id == map).unwrap();
    map.name.all()[language]
}

#[test]
fn a_match_from_the_lobby_to_the_score() {
    let buttons = include_str!("../fonts/continue.txt").lines();
    let play = |language: usize, button: &str| {
        let mut player = Player::new(|_| ());
        let (lobby, black) = (Scene::new(60), Scene::new(0).with_bar());
        assert_eq!(player.show(Some(&lobby), 5), "-");
        assert_eq!(player.show(Some(&black), 5), "-");
        let title = Scene::title(name("coal-tower", language));
        assert_eq!(player.show(Some(&title), 2), "coal-tower", "{button}");
        assert_eq!(player.app.borrow().show(), Show::Map);
        assert_eq!(player.show(Some(&title), 2), "coal-tower");
        assert_eq!(player.show(Some(&Scene::new(80)), 15), "coal-tower");
        assert_eq!(player.app.borrow().show(), Show::Nothing);
        assert_eq!(player.show(Some(&Scene::score(button)), 1), "-", "{button}");
        assert_eq!(player.show(Some(&lobby), 5), "-");
    };
    thread::scope(|scope| {
        for (language, button) in buttons.enumerate() {
            scope.spawn(move || play(language, button));
        }
    });
}

#[test]
fn a_missed_title_and_the_match_details() {
    let mut player = Player::new(|_| ());
    let (black, play) = (Scene::new(0).with_bar(), Scene::new(80));
    let title = Scene::title(name("coal-tower", 0));
    player.show(Some(&title), 4);
    assert_eq!(player.show(Some(&play), 10), "coal-tower");
    // The next match starts while the player is in another program.
    assert_eq!(player.show(None, 20), "coal-tower");
    assert_eq!(player.show(Some(&play), 10), "coal-tower");
    // This time there is a title, but nobody could read it.
    player.show(Some(&black), 10);
    player.show(Some(&Scene::new(90).with_bar()), 5);
    assert_eq!(player.show(Some(&play), 10), "coal-tower?");
    let details = Scene::details("Ormond - Mount Ormond Resort");
    assert_eq!(player.show(Some(&details), 3), "mount-ormond-resort");
    assert_eq!(player.show(Some(&play), 5), "mount-ormond-resort");
}

#[test]
fn everything_else_on_the_screen_does_not_stop_the_reading() {
    let mut player = Player::new(|settings| {
        let widgets = &mut settings.widgets;
        widgets.streak.shown = true;
        widgets.score.shown = true;
        settings.killer = Some(Killer::Huntress);
        settings.auto_open = AutoOpen::Stay;
    });
    player.show(Some(&Scene::new(60)), 5);
    let mut app = player.app.borrow_mut();
    app.press_crosshair_key(GAME);
    app.press_timer_key(0, GAME);
    app.press_timer_key(1, GAME);
    drop(app);
    let title = Scene::title(name("coal-tower", 0));
    assert_eq!(player.show(Some(&title), 4), "coal-tower");
    assert_eq!(player.app.borrow().show(), Show::Map);
    let view = player.app.borrow().overlay.view();
    let shown = (
        view.widgets.len(),
        view.timers.len(),
        view.crosshair.is_some(),
    );
    assert_eq!(shown, (2, 2, true));
    assert_eq!(player.show(Some(&Scene::score("CONTINUE")), 3), "-");
}

#[test]
fn the_score_screen_brings_the_reminder_once() {
    let mut player = Player::new(|settings| settings.widgets.streak.shown = true);
    let title = Scene::title(name("coal-tower", 0));
    let (play, score) = (Scene::new(80), Scene::score("CONTINUE"));
    let mut reminds_after = |scene, seconds| {
        player.show(Some(scene), seconds);
        player.app.borrow().overlay.view().reminder.is_some()
    };
    assert!(!reminds_after(&title, 4));
    assert!(!reminds_after(&play, 130));
    assert!(reminds_after(&score, 3));
    assert!(!reminds_after(&score, 10));
    assert!(!reminds_after(&score, 20));
    assert!(!reminds_after(&Scene::new(60), 5));
}

#[test]
fn the_streak_and_the_crosshair_go_with_the_killer() {
    let mut player = Player::new(|settings| {
        settings.widgets.streak.shown = true;
        settings.killer = Some(Killer::Other);
    });
    let chosen = |player: &Player| {
        let view = player.app.borrow().overlay.view();
        (view.streaks.playing, view.settings.killer)
    };
    for (name, id, crosshair) in [
        ("Die Jägerin", "huntress", Killer::Huntress),
        ("Лич", "lich", Killer::Other),
        ("El Ejecutor", "executioner", Killer::PyramidHead),
    ] {
        player.show(Some(&Scene::lobby(name)), 3);
        assert_eq!(chosen(&player), (id.to_owned(), Some(crosshair)));
        // The player is a survivor now, or this is a custom match.
        player.show(Some(&Scene::lobby("")), 3);
        player.show(Some(&Scene::title(self::name("coal-tower", 0))), 4);
        player.show(Some(&Scene::new(80)), 5);
        player.show(Some(&Scene::score("CONTINUE")), 3);
        assert_eq!(chosen(&player), (id.to_owned(), Some(crosshair)));
    }
}

#[test]
fn a_web_page_may_cover_the_button() {
    let mut player = Player::new(|settings| {
        settings.pages = vec![page("example.com/song")];
        settings.pages[0].place = FreePlace { x: 1000, y: 1000 };
    });
    let mut app = player.app.borrow_mut();
    app.see_active(GAME);
    let actions = app.overlay.page_loaded(0, true);
    app.act(actions);
    let place = app.pages[0].unwrap();
    let button = Spot::Button.area(SCREEN.0);
    assert!(place.overlaps(button) && place.y + place.height == SCREEN.0.height);
    drop(app);
    let title = Scene::title(name("coal-tower", 0));
    assert_eq!(player.show(Some(&title), 4), "coal-tower");
    assert_eq!(player.show(Some(&Scene::new(80)), 15), "coal-tower");
    assert_eq!(player.show(Some(&Scene::score("CONTINUE")), 2), "-");
}

#[test]
fn a_web_page_may_cover_the_end_of_the_killers_name() {
    for height in [1080, 1440, 2160] {
        let mut player = Player::new(|settings| {
            settings.widgets.streak.shown = true;
            settings.pages = vec![page("neatqueue.com/overlay/1/2")];
            settings.pages[0].place = FreePlace { x: 1000, y: 1000 };
            settings.pages[0].width = 400;
            settings.pages[0].height = 120;
        })
        .on_screen(height);
        let mut app = player.app.borrow_mut();
        app.see_active(GAME);
        let actions = app.overlay.page_loaded(0, true);
        app.act(actions);
        let place = app.pages[0].unwrap();
        assert!(place.overlaps(Spot::Killer.area(player.game)));
        drop(app);
        for (name, id) in [
            ("The Lich", "lich"),
            ("The Skull Merchant", "skull-merchant"),
            ("Дух", "spirit"),
        ] {
            // The page has white text of its own.
            let scene = Scene::lobby(name).with(&[0; 120 * 400], 400, 1520, 960);
            player.show(Some(&scene), 3);
            let playing = player.app.borrow().overlay.view().streaks.playing;
            assert_eq!(playing, id, "{height}");
        }
    }
}

/// Plays one recording. Returns what went wrong.
fn play(folder: &Path) -> Vec<String> {
    let story = fs::read_to_string(folder.join("story.txt")).unwrap();
    let mut player = Player::new(|_| ());
    let mut faults = vec![];
    for (line, number) in story.lines().zip(1..) {
        if let Some(height) = line.strip_prefix("height ") {
            player = player.on_screen(height.parse().unwrap());
            continue;
        }
        let [seconds, picture, expected] = line.split_whitespace().collect::<Vec<_>>()[..] else {
            assert!(line.is_empty() || line.starts_with('#'), "{line}");
            continue;
        };
        let scene = Scene::load(&folder.join(picture));
        let map = player.show(Some(&scene), seconds.parse().unwrap());
        if expected != "*" && map != expected {
            let name = folder.file_name().unwrap().display();
            faults.push(format!("{name}, line {number}: {line}, but was {map}"));
        }
    }
    faults
}

#[test]
#[ignore = "needs recordings of the game"]
fn recorded_matches() {
    let folder = env::var("RECORDINGS").expect("RECORDINGS has the folder with the recordings");
    let folders = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path());
    let folders: Vec<_> = folders
        .filter(|path| path.join("story.txt").exists())
        .collect();
    assert!(!folders.is_empty(), "there are no recordings");
    let faults: Vec<String> = thread::scope(|scope| {
        let players = folders
            .iter()
            .map(|folder| scope.spawn(move || play(folder)));
        let players: Vec<_> = players.collect();
        players
            .into_iter()
            .flat_map(|player| player.join().unwrap())
            .collect()
    });
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    println!("{} recordings are right", folders.len());
}
