use japan_reverse_geocoder::Geocoder;

fn main() {
    let geocoder = Geocoder::new();
    println!("データバージョン: {}", geocoder.data_version());
    println!("収録件数: {}", geocoder.len());

    let spots = [
        ("東京駅", 35.6812, 139.7671),
        ("大阪駅", 34.7024, 135.4959),
        ("札幌駅", 43.0686, 141.3508),
        ("那覇市役所", 26.2124, 127.6809),
        ("京都駅", 34.9858, 135.7588),
        ("名古屋駅", 35.1709, 136.8815),
    ];
    for (name, lat, lon) in spots {
        let r = geocoder.reverse_geocode(lat, lon).unwrap();
        println!(
            "{name}: {}{}{} ({:.0}m)",
            r.address.prefecture, r.address.city, r.address.town, r.distance_meters
        );
    }
}
