use std::fmt;

/// このライブラリのエラー型
#[derive(Debug)]
pub enum Error {
    /// 座標が日本のメッシュ範囲（北緯20〜46度、東経122〜154度）の外
    OutOfJapanRange {
        /// 指定された緯度
        lat: f64,
        /// 指定された経度
        lon: f64,
    },
    /// データファイルの形式が不正
    InvalidData(String),
    /// データファイルの読み込みエラー
    Io(std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::OutOfJapanRange { lat, lon } => {
                write!(
                    f,
                    "coordinate ({lat}, {lon}) is outside of Japan's range (lat 20-46, lon 122-154)"
                )
            }
            Error::InvalidData(msg) => write!(f, "invalid data: {msg}"),
            Error::Io(e) => write!(f, "I/O error: {e}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}
