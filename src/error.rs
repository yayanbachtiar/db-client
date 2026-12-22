use serde::Serialize;
use thiserror::Error;

/// Typed errors returned by the database core and displayed verbatim in the UI.
#[derive(Debug, Error, Serialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum AppError {
    #[error("Koneksi tidak ditemukan: {0}")]
    ConnectionNotFound(String),

    #[error("Koneksi production bersifat read-only; operasi tulis ditolak")]
    ReadOnlyConnection,

    #[error("Tabel tanpa primary key tidak dapat diedit: {schema}.{table}")]
    MissingPrimaryKey { schema: String, table: String },

    #[error(
        "Jumlah baris yang berubah tidak sesuai dugaan (diharapkan {expected}, aktual {actual}); transaksi dibatalkan"
    )]
    UnexpectedRowCount { expected: u64, actual: u64 },

    #[error("Kesalahan database: {0}")]
    Database(String),

    #[error("Kesalahan Keychain: {0}")]
    Keychain(String),

    #[error("Kesalahan I/O: {0}")]
    Io(String),

    #[error("Kesalahan validasi: {0}")]
    Validation(String),

    #[error("Fitur belum diimplementasikan pada tahap ini: {0}")]
    NotImplemented(String),
}
