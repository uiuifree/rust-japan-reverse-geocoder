# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-07-14

### Added
- 初回リリース
- 国土交通省「位置参照情報」（大字・町丁目レベル、19.0b、全国191,106件）の同梱データ
- 逆ジオコーディングAPI
  - `reverse_geocode`: 最近傍1件
  - `nearest`: 近い順k件
  - `within_radius`: 半径内列挙（近い順）
- [jismeshcode](https://crates.io/crates/jismeshcode)の2次メッシュによる空間インデックス（リング拡張探索）
- `embedded-data`フィーチャー（デフォルト有効）。無効時は`from_path`/`from_reader`/`from_bytes`でデータを実行時ロード
- データ変換ツール`tools/build-data`（位置参照情報CSV → 圧縮バイナリ）

[Unreleased]: https://github.com/uiuifree/rust-japan-reverse-geocoder/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/uiuifree/rust-japan-reverse-geocoder/releases/tag/v0.1.0
