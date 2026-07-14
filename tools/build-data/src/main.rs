//! 位置参照情報（大字・町丁目レベル）CSVを圧縮バイナリに変換するツール
//!
//! 使い方:
//!   cargo run -p build-data --release -- <CSVディレクトリ> <出力ファイル> <データバージョン表記>
//!   例: cargo run -p build-data --release -- data/raw/extracted data/isj.bin "19.0b"
//!
//! バイナリ形式はライブラリ本体（src/store.rs）のドキュメントを参照。
//! 形式を変更する場合は必ず両方を同時に更新すること。

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use jismeshcode::{coord_to_mesh, Coordinate, MeshLevel};

const FORMAT_VERSION: u16 = 1;
const MAGIC: &[u8; 4] = b"JRGD";

/// CSVの必須列（この順序であることをヘッダで検証する）
const EXPECTED_HEADERS: [&str; 8] = [
    "都道府県コード",
    "都道府県名",
    "市区町村コード",
    "市区町村名",
    "大字町丁目コード",
    "大字町丁目名",
    "緯度",
    "経度",
];

struct RawRecord {
    pref_code: u8,
    pref_name: String,
    city_code: u32,
    city_name: String,
    town_code: u64,
    town_name: String,
    lat: f64,
    lon: f64,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        eprintln!("usage: build-data <csv-dir> <output-file> <data-version>");
        return ExitCode::FAILURE;
    }
    match run(Path::new(&args[1]), Path::new(&args[2]), &args[3]) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(csv_dir: &Path, output: &Path, data_version: &str) -> Result<(), String> {
    let mut csv_files = Vec::new();
    collect_csv_files(csv_dir, &mut csv_files)?;
    if csv_files.is_empty() {
        return Err(format!("no CSV files found under {}", csv_dir.display()));
    }
    csv_files.sort();
    println!("CSV files: {}", csv_files.len());

    let mut records = Vec::new();
    let mut skipped = 0usize;
    for file in &csv_files {
        read_csv(file, &mut records, &mut skipped)?;
    }
    println!("records: {}, skipped: {}", records.len(), skipped);

    let payload = build_payload(&mut records, data_version)?;
    println!("uncompressed payload: {} bytes", payload.len());

    let compressed = miniz_oxide::deflate::compress_to_vec(&payload, 10);
    println!("compressed: {} bytes", compressed.len());

    fs::write(output, &compressed).map_err(|e| format!("write {}: {e}", output.display()))?;
    println!("wrote {}", output.display());
    Ok(())
}

fn collect_csv_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("read_dir {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            collect_csv_files(&path, out)?;
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("csv"))
        {
            out.push(path);
        }
    }
    Ok(())
}

fn read_csv(path: &Path, records: &mut Vec<RawRecord>, skipped: &mut usize) -> Result<(), String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|mut f| f.read_to_end(&mut bytes))
        .map_err(|e| format!("read {}: {e}", path.display()))?;

    // 19.0b以降はUTF-8、古い年度はShift_JIS。UTF-8として妥当ならそのまま使う
    let text = match std::str::from_utf8(&bytes) {
        Ok(s) => std::borrow::Cow::Borrowed(s),
        Err(_) => {
            let (decoded, _, had_errors) = encoding_rs::SHIFT_JIS.decode(&bytes);
            if had_errors {
                return Err(format!(
                    "{}: UTF-8でもShift_JISでもデコードできません",
                    path.display()
                ));
            }
            decoded
        }
    };

    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(text.as_bytes());

    let headers = reader.headers().map_err(|e| e.to_string())?.clone();
    for (i, expected) in EXPECTED_HEADERS.iter().enumerate() {
        let actual = headers.get(i).unwrap_or("");
        // BOMや「"」の混入に備えtrimして比較する
        if actual.trim_start_matches('\u{feff}').trim() != *expected {
            return Err(format!(
                "{}: 列{}のヘッダが想定外です（expected: {expected}, actual: {actual}）",
                path.display(),
                i + 1
            ));
        }
    }

    for result in reader.records() {
        let row = result.map_err(|e| format!("{}: {e}", path.display()))?;
        let get = |i: usize| row.get(i).unwrap_or("").trim();

        let lat: f64 = match get(6).parse() {
            Ok(v) => v,
            Err(_) => {
                *skipped += 1;
                continue;
            }
        };
        let lon: f64 = match get(7).parse() {
            Ok(v) => v,
            Err(_) => {
                *skipped += 1;
                continue;
            }
        };
        // 日本のメッシュ範囲外の座標（データ不備）はスキップ
        if Coordinate::new(lat, lon).is_err() {
            *skipped += 1;
            continue;
        }

        let pref_code: u8 = get(0)
            .parse()
            .map_err(|_| format!("{}: 都道府県コードが数値でない: {}", path.display(), get(0)))?;
        let city_code: u32 = get(2)
            .parse()
            .map_err(|_| format!("{}: 市区町村コードが数値でない: {}", path.display(), get(2)))?;
        let town_code: u64 = get(4).parse().map_err(|_| {
            format!(
                "{}: 大字町丁目コードが数値でない: {}",
                path.display(),
                get(4)
            )
        })?;

        records.push(RawRecord {
            pref_code,
            pref_name: get(1).to_string(),
            city_code,
            city_name: get(3).to_string(),
            town_code,
            town_name: get(5).to_string(),
            lat,
            lon,
        });
    }
    Ok(())
}

fn build_payload(records: &mut [RawRecord], data_version: &str) -> Result<Vec<u8>, String> {
    // 都道府県テーブル（コード順）
    let mut pref_map: HashMap<u8, String> = HashMap::new();
    for r in records.iter() {
        pref_map
            .entry(r.pref_code)
            .or_insert_with(|| r.pref_name.clone());
    }
    let mut prefs: Vec<(u8, String)> = pref_map.into_iter().collect();
    prefs.sort();
    let pref_idx: HashMap<u8, u8> = prefs
        .iter()
        .enumerate()
        .map(|(i, (code, _))| (*code, i as u8))
        .collect();

    // 市区町村テーブル（コード順）
    let mut city_map: HashMap<u32, (u8, String)> = HashMap::new();
    for r in records.iter() {
        city_map
            .entry(r.city_code)
            .or_insert_with(|| (pref_idx[&r.pref_code], r.city_name.clone()));
    }
    let mut cities: Vec<(u32, u8, String)> = city_map
        .into_iter()
        .map(|(code, (p, name))| (code, p, name))
        .collect();
    cities.sort();
    if cities.len() > u16::MAX as usize {
        return Err(format!("市区町村数がu16を超過: {}", cities.len()));
    }
    let city_idx: HashMap<u32, u16> = cities
        .iter()
        .enumerate()
        .map(|(i, (code, _, _))| (*code, i as u16))
        .collect();

    // 大字町丁目名テーブル（重複排除、辞書順）
    let mut town_names: Vec<String> = records.iter().map(|r| r.town_name.clone()).collect();
    town_names.sort();
    town_names.dedup();
    let town_name_idx: HashMap<&str, u32> = town_names
        .iter()
        .enumerate()
        .map(|(i, name)| (name.as_str(), i as u32))
        .collect();

    // 2次メッシュコードを計算し、メッシュ順にソート
    let mesh_of = |r: &RawRecord| -> Result<u32, String> {
        let coord = Coordinate::new(r.lat, r.lon).map_err(|e| e.to_string())?;
        let mesh = coord_to_mesh(coord, MeshLevel::Second).map_err(|e| e.to_string())?;
        Ok(mesh.code() as u32)
    };
    let mut keyed: Vec<(u32, usize)> = Vec::with_capacity(records.len());
    for (i, r) in records.iter().enumerate() {
        keyed.push((mesh_of(r)?, i));
    }
    keyed.sort_by_key(|&(mesh, i)| {
        let r = &records[i];
        (mesh, r.city_code, r.town_code)
    });

    // メッシュ索引（mesh_code → レコード範囲）
    let mut mesh_index: Vec<(u32, u32, u32)> = Vec::new();
    for (pos, &(mesh, _)) in keyed.iter().enumerate() {
        match mesh_index.last_mut() {
            Some((m, _, len)) if *m == mesh => *len += 1,
            _ => mesh_index.push((mesh, pos as u32, 1)),
        }
    }

    // シリアライズ（リトルエンディアン固定レイアウト）
    let mut buf = Vec::new();
    buf.extend_from_slice(MAGIC);
    buf.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    write_str8(&mut buf, data_version)?;

    buf.push(prefs.len() as u8);
    for (code, name) in &prefs {
        buf.push(*code);
        write_str16(&mut buf, name)?;
    }

    buf.extend_from_slice(&(cities.len() as u16).to_le_bytes());
    for (code, p, name) in &cities {
        buf.extend_from_slice(&code.to_le_bytes());
        buf.push(*p);
        write_str16(&mut buf, name)?;
    }

    buf.extend_from_slice(&(town_names.len() as u32).to_le_bytes());
    for name in &town_names {
        write_str16(&mut buf, name)?;
    }

    buf.extend_from_slice(&(keyed.len() as u32).to_le_bytes());
    for &(_, i) in &keyed {
        let r = &records[i];
        buf.extend_from_slice(&city_idx[&r.city_code].to_le_bytes());
        buf.extend_from_slice(&town_name_idx[r.town_name.as_str()].to_le_bytes());
        buf.extend_from_slice(&r.town_code.to_le_bytes());
        buf.extend_from_slice(&((r.lat * 1e6).round() as i32).to_le_bytes());
        buf.extend_from_slice(&((r.lon * 1e6).round() as i32).to_le_bytes());
    }

    buf.extend_from_slice(&(mesh_index.len() as u32).to_le_bytes());
    for (mesh, start, len) in &mesh_index {
        buf.extend_from_slice(&mesh.to_le_bytes());
        buf.extend_from_slice(&start.to_le_bytes());
        buf.extend_from_slice(&len.to_le_bytes());
    }

    Ok(buf)
}

fn write_str8(buf: &mut Vec<u8>, s: &str) -> Result<(), String> {
    let bytes = s.as_bytes();
    if bytes.len() > u8::MAX as usize {
        return Err(format!("string too long: {s}"));
    }
    buf.push(bytes.len() as u8);
    buf.extend_from_slice(bytes);
    Ok(())
}

fn write_str16(buf: &mut Vec<u8>, s: &str) -> Result<(), String> {
    let bytes = s.as_bytes();
    if bytes.len() > u16::MAX as usize {
        return Err(format!("string too long: {s}"));
    }
    buf.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
    buf.extend_from_slice(bytes);
    Ok(())
}
