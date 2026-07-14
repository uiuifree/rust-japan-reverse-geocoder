#![cfg(feature = "embedded-data")]

use japan_reverse_geocoder::{Error, Geocoder};
use std::sync::OnceLock;

/// Geocoderの構築は数十msかかるためテスト間で共有する
fn geocoder() -> &'static Geocoder {
    static GEOCODER: OnceLock<Geocoder> = OnceLock::new();
    GEOCODER.get_or_init(Geocoder::new)
}

#[test]
fn test_data_loaded() {
    let g = geocoder();
    assert!(
        g.len() > 150_000,
        "全国データは15万件以上のはず: {}",
        g.len()
    );
    assert!(!g.is_empty());
    assert_eq!(g.data_version(), "19.0b");
}

#[test]
fn test_tokyo_station() {
    let r = geocoder().reverse_geocode(35.6812, 139.7671).unwrap();
    assert_eq!(r.address.prefecture, "東京都");
    assert_eq!(r.address.prefecture_code, 13);
    assert_eq!(r.address.city, "千代田区");
    assert_eq!(r.address.city_code, 13101);
    assert_eq!(r.address.town, "丸の内一丁目");
    assert!(r.distance_meters < 500.0);
}

#[test]
fn test_major_cities() {
    let cases = [
        (34.7024, 135.4959, "大阪府", "大阪市北区"),
        (43.0686, 141.3508, "北海道", "札幌市北区"),
        (26.2124, 127.6809, "沖縄県", "那覇市"),
        (34.9858, 135.7588, "京都府", "京都市下京区"),
        (35.1709, 136.8815, "愛知県", "名古屋市中村区"),
    ];
    for (lat, lon, pref, city) in cases {
        let r = geocoder().reverse_geocode(lat, lon).unwrap();
        assert_eq!(r.address.prefecture, pref, "({lat}, {lon})");
        assert_eq!(r.address.city, city, "({lat}, {lon})");
        assert!(r.distance_meters < 1000.0, "({lat}, {lon})");
    }
}

#[test]
fn test_remote_island() {
    // 小笠原諸島・父島（周囲の2次メッシュがほぼ空でもリング拡張で見つかる）
    let r = geocoder().reverse_geocode(27.0944, 142.1918).unwrap();
    assert_eq!(r.address.prefecture, "東京都");
    assert_eq!(r.address.city, "小笠原村");
}

#[test]
fn test_sea_coordinate_returns_nearest_land() {
    // 東京湾の海上 → 最寄りの陸地の町丁目が返る（結果は保証しないが成功はする）
    let r = geocoder().reverse_geocode(35.5, 139.9).unwrap();
    assert!(!r.address.prefecture.is_empty());
    assert!(r.distance_meters > 0.0);
}

#[test]
fn test_out_of_japan_range() {
    let g = geocoder();
    for (lat, lon) in [
        (48.8566, 2.3522),   // パリ
        (40.7128, -74.0060), // ニューヨーク
        (50.0, 139.0),       // 北緯46度超
        (35.0, 121.0),       // 東経122度未満
    ] {
        assert!(
            matches!(
                g.reverse_geocode(lat, lon),
                Err(Error::OutOfJapanRange { .. })
            ),
            "({lat}, {lon})は範囲外エラーになるべき"
        );
    }
}

#[test]
fn test_nearest_ordering_and_count() {
    let results = geocoder().nearest(35.6812, 139.7671, 10).unwrap();
    assert_eq!(results.len(), 10);

    // 距離昇順
    for pair in results.windows(2) {
        assert!(pair[0].distance_meters <= pair[1].distance_meters);
    }

    // 1件目はreverse_geocodeと一致
    let top = geocoder().reverse_geocode(35.6812, 139.7671).unwrap();
    assert_eq!(results[0].address, top.address);
}

#[test]
fn test_nearest_k_zero() {
    assert!(geocoder().nearest(35.6812, 139.7671, 0).unwrap().is_empty());
}

#[test]
fn test_nearest_k_one_equals_reverse_geocode() {
    // 郊外・境界付近を含む複数地点で、k=1がリング打ち切りに関係なく安定していること
    let coords = [
        (35.6812, 139.7671),
        (36.5626, 138.5364),
        (27.0944, 142.1918),
        (45.4155, 141.6730), // 稚内
    ];
    for (lat, lon) in coords {
        let a = geocoder().reverse_geocode(lat, lon).unwrap();
        let b = &geocoder().nearest(lat, lon, 1).unwrap()[0];
        assert_eq!(a.address, b.address, "({lat}, {lon})");
    }
}

#[test]
fn test_within_radius() {
    let results = geocoder().within_radius(35.6812, 139.7671, 1000.0).unwrap();
    assert!(!results.is_empty());
    for r in &results {
        assert!(r.distance_meters <= 1000.0);
    }
    // 距離昇順
    for pair in results.windows(2) {
        assert!(pair[0].distance_meters <= pair[1].distance_meters);
    }

    // 半径を広げると件数は単調増加
    let wider = geocoder().within_radius(35.6812, 139.7671, 3000.0).unwrap();
    assert!(wider.len() > results.len());
}

#[test]
fn test_within_radius_edge_cases() {
    let g = geocoder();
    // 半径0m: 代表点に完全一致しない限り空
    let r0 = g.within_radius(35.6812, 139.7671, 0.0).unwrap();
    assert!(r0.iter().all(|r| r.distance_meters == 0.0));
    // 負の半径・NaNは空
    assert!(g
        .within_radius(35.6812, 139.7671, -100.0)
        .unwrap()
        .is_empty());
    assert!(g
        .within_radius(35.6812, 139.7671, f64::NAN)
        .unwrap()
        .is_empty());
}

#[test]
fn test_within_radius_consistent_with_nearest() {
    // 半径検索の結果数がkを超える場合、nearestの上位と一致する
    let radius_results = geocoder().within_radius(35.6812, 139.7671, 2000.0).unwrap();
    let k = radius_results.len().min(5);
    let nearest_results = geocoder().nearest(35.6812, 139.7671, k).unwrap();
    for (a, b) in radius_results.iter().zip(nearest_results.iter()) {
        assert_eq!(a.address, b.address);
    }
}

#[test]
fn test_address_codes_format() {
    let r = geocoder().reverse_geocode(35.6812, 139.7671).unwrap();
    // 市区町村コードは5桁で都道府県コードから始まる
    assert_eq!(r.address.city_code / 1000, r.address.prefecture_code as u32);
    // 大字町丁目コードは市区町村コードから始まる12桁
    assert_eq!(r.address.town_code / 10_000_000, r.address.city_code as u64);
    // 代表点座標は日本の範囲内
    assert!((20.0..=46.0).contains(&r.address.lat));
    assert!((122.0..=154.0).contains(&r.address.lon));
}

#[test]
fn test_from_bytes_matches_embedded() {
    // 同じデータファイルからfrom_bytesで構築しても同じ結果になる
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/data/isj.bin")).unwrap();
    let g = Geocoder::from_bytes(&bytes).unwrap();
    assert_eq!(g.len(), geocoder().len());

    let a = g.reverse_geocode(35.6812, 139.7671).unwrap();
    let b = geocoder().reverse_geocode(35.6812, 139.7671).unwrap();
    assert_eq!(a.address, b.address);
}

#[test]
fn test_from_path_and_reader() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/data/isj.bin");
    let g = Geocoder::from_path(path).unwrap();
    assert_eq!(g.len(), geocoder().len());

    let file = std::fs::File::open(path).unwrap();
    let g = Geocoder::from_reader(file).unwrap();
    assert_eq!(g.len(), geocoder().len());
}

#[test]
fn test_invalid_data() {
    assert!(matches!(
        Geocoder::from_bytes(b"not a valid file"),
        Err(Error::InvalidData(_))
    ));
    assert!(matches!(
        Geocoder::from_path("/nonexistent/path/isj.bin"),
        Err(Error::Io(_))
    ));
}

/// 総当たりとの照合: メッシュ索引による最近傍が全件走査と一致することを確認
#[test]
fn test_nearest_matches_brute_force() {
    let g = geocoder();
    // 都市部・郊外・境界・離島の各代表点
    let coords = [
        (35.6812, 139.7671),
        (36.5626, 138.5364),
        (33.5904, 130.4017), // 博多
        (27.0944, 142.1918), // 父島
        (34.0, 139.5),       // 伊豆諸島近海
    ];
    for (lat, lon) in coords {
        let fast = g.reverse_geocode(lat, lon).unwrap();
        // 全件から総当たりで最小距離を求める
        let mut best = f64::INFINITY;
        for r in g.nearest(lat, lon, g.len()).unwrap() {
            if r.distance_meters < best {
                best = r.distance_meters;
            }
        }
        assert!(
            (fast.distance_meters - best).abs() < 1e-9,
            "({lat}, {lon}): fast={} brute={best}",
            fast.distance_meters
        );
    }
}
