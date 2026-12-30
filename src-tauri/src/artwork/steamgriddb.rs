//! Looks for pictures on <https://www.steamgriddb.com>. Only used if the user has
//! switched it on and entered a key of their own.

use std::{
    io::Read,
    thread,
    time::{Duration, Instant},
};

use reqwest::{StatusCode, Url, blocking, redirect};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    library::{Game, PictureKind, images::MAX_FILE_BYTES},
    sources::SourceId,
};

const API: &str = "https://www.steamgriddb.com/api/v2";
const DOMAIN: &str = "steamgriddb.com";
/// The page where users find their key.
pub const KEY_PAGE: &str = "https://www.steamgriddb.com/profile/preferences/api";
const TIMEOUT: Duration = Duration::from_secs(20);
/// For a whole picture, however slowly it arrives.
const DOWNLOAD_LIMIT: Duration = Duration::from_secs(180);
const RESULTS: usize = 24;

/// A game as SteamGridDB knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Match {
    pub id: u64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Picture {
    pub url: String,
    pub thumb: String,
}

#[derive(Deserialize)]
struct Answer<T> {
    data: T,
}

pub struct Client {
    api: Url,
    http: blocking::Client,
    key: Option<String>,
}

/// The web client and the key store of Linux do not work on the threads that
/// answer the interface, so they get one of their own.
pub fn apart<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    thread::scope(|scope| match scope.spawn(work).join() {
        Ok(result) => result,
        Err(panic) => std::panic::resume_unwind(panic),
    })
}

impl Client {
    pub fn new(key: &str) -> AppResult<Self> {
        Self::at(&api_address(), Some(key.to_owned()))
    }

    /// For downloads, which need no key.
    pub fn public() -> AppResult<Self> {
        Self::at(&api_address(), None)
    }

    fn at(api: &str, key: Option<String>) -> AppResult<Self> {
        let failed = |error: &dyn std::fmt::Display| {
            AppError::new(ErrorCode::ArtworkOnline, Cause::Unknown).details(error)
        };
        let api = Url::parse(api).map_err(|error| failed(&error))?;
        let secure = api.scheme() == "https";
        let http = apart(|| {
            blocking::Client::builder()
                .user_agent(concat!("Dumboojoo-Launcher/", env!("CARGO_PKG_VERSION")))
                .timeout(TIMEOUT)
                .https_only(secure)
                .redirect(redirect::Policy::limited(3))
                .build()
        })
        .map_err(|error| failed(&error))?;
        Ok(Self { api, http, key })
    }

    /// Asks for something harmless, just to see whether the key is accepted.
    pub fn test(&self) -> AppResult<()> {
        self.get::<Vec<Match>>(&["search", "autocomplete", "portal"], &[])
            .map(drop)
    }

    /// Games that could be the wanted one, the best first.
    pub fn find(&self, source: SourceId, source_id: &str, name: &str) -> AppResult<Vec<Match>> {
        // The number of a Steam game is certain, a name is only a guess.
        if source == SourceId::Steam
            && let Some(game) = self.get::<Match>(&["games", "steam", source_id], &[])?
        {
            return Ok(vec![game]);
        }
        let name = name.trim();
        if name.is_empty() {
            return Ok(Vec::new());
        }
        let found = self.get::<Vec<Match>>(&["search", "autocomplete", name], &[])?;
        let mut found = found.unwrap_or_default();
        // The sorting is stable, so the order of the search stays otherwise.
        found.sort_by_key(|game| !same_title(&game.name, name));
        found.truncate(10);
        Ok(found)
    }

    /// Only a game that is certainly the right one, for pictures nobody looks at first.
    pub fn find_certain(&self, game: &Game) -> AppResult<Option<Match>> {
        if game.source == SourceId::Steam
            && let Some(found) = self.get::<Match>(&["games", "steam", &game.source_id], &[])?
        {
            return Ok(Some(found));
        }
        // From here on it is only a name, for Steam games too.
        let found = self.find(SourceId::Manual, "", &game.name)?;
        Ok(found
            .into_iter()
            .next()
            .filter(|found| same_title(&found.name, &game.name)))
    }

    pub fn pictures(&self, game: u64, kind: PictureKind) -> AppResult<Vec<Picture>> {
        let (list, filter): (&str, &[(&str, &str)]) = match kind {
            PictureKind::Cover => ("grids", &[("dimensions", "600x900,342x482,660x930")]),
            PictureKind::Hero => ("heroes", &[]),
            PictureKind::Logo => ("logos", &[]),
            PictureKind::Icon => ("icons", &[("mimes", "image/png")]),
        };
        let mut query = vec![("types", "static"), ("nsfw", "false"), ("humor", "false")];
        query.extend(filter);
        let found = self.get::<Vec<Picture>>(&[list, "game", &game.to_string()], &query)?;
        Ok(found
            .unwrap_or_default()
            .into_iter()
            .filter(|picture| self.is_allowed(&picture.url) && self.is_allowed(&picture.thumb))
            .take(RESULTS)
            .collect())
    }

    pub fn download(&self, address: &str) -> AppResult<Vec<u8>> {
        let failed =
            |cause| AppError::new(ErrorCode::ImageImport, cause).with("path", "SteamGridDB");
        if !self.is_allowed(address) {
            return Err(failed(Cause::Unknown).details("unexpected address"));
        }
        apart(|| {
            let answer = self
                .http
                .get(address)
                .send()
                .map_err(|error| failed(network_cause(&error)).details(error.without_url()))?;
            match answer.status() {
                status if status.is_success() => {}
                // Only this one picture is gone, everything else still works.
                status @ (StatusCode::NOT_FOUND | StatusCode::GONE) => {
                    return Err(failed(Cause::ImageUnreadable).details(status));
                }
                status => return Err(failed(Cause::ServiceProblem).details(status)),
            }
            read_within(answer, DOWNLOAD_LIMIT)
                .map_err(|(cause, details)| failed(cause).details(details))
        })
    }

    /// Addresses come from the answers of a web page, so they are checked.
    fn is_allowed(&self, address: &str) -> bool {
        let Ok(url) = Url::parse(address) else {
            return false;
        };
        let host = url.host_str().unwrap_or_default();
        let own = host == DOMAIN || host.ends_with(&format!(".{DOMAIN}"));
        (url.scheme() == "https" && own) || url.origin() == self.api.origin()
    }

    /// `None` if there is nothing under this address.
    fn get<T: DeserializeOwned + Send>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
    ) -> AppResult<Option<T>> {
        let failed = |cause| AppError::new(ErrorCode::ArtworkOnline, cause);
        let mut url = self.api.clone();
        // Names can contain anything, so they are not simply put into the address.
        if let Ok(mut parts) = url.path_segments_mut() {
            parts.extend(path);
        }
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        apart(|| {
            let mut request = self.http.get(url);
            if let Some(key) = &self.key {
                request = request.bearer_auth(key);
            }
            // The address would tell the name of the game to the log file.
            let answer = request
                .send()
                .map_err(|error| failed(network_cause(&error)).details(error.without_url()))?;
            let status = answer.status();
            match status {
                StatusCode::NOT_FOUND => Ok(None),
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                    Err(failed(Cause::KeyRejected).details(status))
                }
                StatusCode::TOO_MANY_REQUESTS => {
                    Err(failed(Cause::TooManyRequests).details(status))
                }
                _ if !status.is_success() => Err(failed(Cause::ServiceProblem).details(status)),
                _ => answer
                    .json::<Answer<T>>()
                    .map(|answer| Some(answer.data))
                    .map_err(|error| failed(Cause::ServiceProblem).details(error.without_url())),
            }
        })
    }
}

/// The time limit of the web client only counts for each small part.
fn read_within(mut answer: impl Read, limit: Duration) -> Result<Vec<u8>, (Cause, String)> {
    let start = Instant::now();
    let mut bytes = Vec::new();
    let mut part = vec![0; 64 * 1024];
    loop {
        let length = answer
            .read(&mut part)
            .map_err(|error| (Cause::Offline, error.to_string()))?;
        if length == 0 {
            return Ok(bytes);
        }
        bytes.extend(part.iter().take(length));
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err((Cause::ImageTooLarge, String::new()));
        }
        if start.elapsed() > limit {
            return Err((Cause::Offline, "the download took too long".into()));
        }
    }
}

fn network_cause(error: &reqwest::Error) -> Cause {
    if error.is_connect() || error.is_timeout() {
        Cause::Offline
    } else {
        Cause::ServiceProblem
    }
}

/// Development builds can use a made-up server, so tests need no key.
fn api_address() -> String {
    if cfg!(debug_assertions)
        && let Ok(address) = std::env::var("DUMBOOJOO_ARTWORK_API")
    {
        return address;
    }
    API.to_owned()
}

/// Ignores capital letters, spaces and signs such as "™".
fn same_title(one: &str, other: &str) -> bool {
    let plain = |text: &str| {
        text.chars()
            .filter(|letter| letter.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let one = plain(one);
    !one.is_empty() && one == plain(other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        sync::mpsc,
    };

    /// Answers one request after the other and reports what was asked.
    fn server(answers: Vec<(u16, String)>) -> (String, mpsc::Receiver<(String, String)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (sender, asked) = mpsc::channel();
        thread::spawn(move || {
            for (status, body) in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let first = lines.next().unwrap().unwrap();
                let mut key = String::new();
                for line in lines.map_while(Result::ok) {
                    if line.is_empty() {
                        break;
                    }
                    if line.to_lowercase().starts_with("authorization:") {
                        key = line;
                    }
                }
                sender.send((first, key)).unwrap();
                write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        (address, asked)
    }

    fn client(address: &str) -> Client {
        Client::at(&format!("{address}/api/v2"), Some("secret".into())).unwrap()
    }

    #[test]
    fn finds_a_game_by_name() {
        let body = r#"{"success":true,"data":[{"id":1,"name":"Tiny Farm 2"},{"id":2,"name":"Tiny Farm™"}]}"#;
        let (address, asked) = server(vec![(200, body.into())]);
        let found = client(&address)
            .find(SourceId::Manual, "x", "Tiny Farm / a?b")
            .unwrap();
        assert_eq!(found.len(), 2);
        let (request, key) = asked.recv().unwrap();
        assert!(
            request.starts_with("GET /api/v2/search/autocomplete/Tiny%20Farm%20%2F%20a%3Fb HTTP"),
            "{request}"
        );
        assert!(key.ends_with("Bearer secret"));
    }

    #[test]
    fn the_same_title_comes_first() {
        let body = r#"{"data":[{"id":1,"name":"Tiny Farm 2"},{"id":2,"name":"Tiny Farm™"}]}"#;
        let (address, _asked) = server(vec![(200, body.into())]);
        let found = client(&address)
            .find(SourceId::Epic, "x", "tiny farm")
            .unwrap();
        assert_eq!(found[0].id, 2);
    }

    #[test]
    fn a_steam_game_is_found_by_its_number_first() {
        let answers = vec![
            (404, r#"{"success":false}"#.into()),
            (200, r#"{"data":[]}"#.into()),
        ];
        let (address, asked) = server(answers);
        let found = client(&address).find(SourceId::Steam, "10", "A").unwrap();
        assert!(found.is_empty());
        assert!(asked.recv().unwrap().0.contains("/games/steam/10 "));
        assert!(asked.recv().unwrap().0.contains("/autocomplete/A "));
    }

    #[test]
    fn another_game_with_a_similar_name_is_not_certain() {
        use crate::library::{Library, test_game};

        let connection = crate::db::open_in_memory();
        let library = Library::new(&connection);
        let mut game = library.game(test_game(&library, "Tiny Farm Demo")).unwrap();
        game.source = SourceId::Steam;
        let similar = r#"{"data":[{"id":1,"name":"Tiny Farm 2"}]}"#;
        let same = r#"{"data":[{"id":2,"name":"Tiny Farm: Demo"}]}"#;
        for (body, expected) in [(similar, None), (same, Some(2))] {
            let (address, _asked) = server(vec![(404, "{}".into()), (200, body.into())]);
            let found = client(&address).find_certain(&game).unwrap();
            assert_eq!(found.map(|found| found.id), expected);
        }
    }

    #[test]
    fn a_download_is_not_allowed_to_take_forever() {
        struct Slow;
        impl Read for Slow {
            fn read(&mut self, part: &mut [u8]) -> std::io::Result<usize> {
                thread::sleep(Duration::from_millis(2));
                part[0] = 1;
                Ok(1)
            }
        }
        let (cause, _) = read_within(Slow, Duration::from_millis(20)).unwrap_err();
        assert_eq!(cause, Cause::Offline);
        let bytes = read_within(&[7; 200_000][..], DOWNLOAD_LIMIT).unwrap();
        assert_eq!(bytes.len(), 200_000);
    }

    #[test]
    fn explains_why_it_did_not_work() {
        for (status, cause) in [
            (401, Cause::KeyRejected),
            (429, Cause::TooManyRequests),
            (500, Cause::ServiceProblem),
        ] {
            let (address, _asked) = server(vec![(status, "{}".into())]);
            assert_eq!(client(&address).test().unwrap_err().cause, cause);
        }
        let (address, _asked) = server(vec![(200, "not json".into())]);
        let error = client(&address).test().unwrap_err();
        assert_eq!(error.cause, Cause::ServiceProblem);
        // Nobody listens on this port any more.
        let closed = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let error = client(&format!("http://{closed}")).test().unwrap_err();
        assert_eq!(error.cause, Cause::Offline);
        assert!(!error.details.contains("secret"));
    }

    #[test]
    fn only_addresses_of_the_service_are_used() {
        let client = Client::at(API, None).unwrap();
        assert!(client.is_allowed("https://cdn2.steamgriddb.com/grid/a.png"));
        for other in [
            "http://cdn2.steamgriddb.com/a.png",
            "https://steamgriddb.com.example.org/a.png",
            "https://notsteamgriddb.com/a.png",
            "file:///C:/secret.png",
            "",
        ] {
            assert!(!client.is_allowed(other), "{other}");
            assert!(client.download(other).is_err());
        }
    }

    #[test]
    fn compares_titles() {
        assert!(same_title("Tiny Farm™", "TINY FARM"));
        assert!(!same_title("Tiny Farm", "Tiny Farm 2"));
        assert!(!same_title("™", "®"));
    }
}
