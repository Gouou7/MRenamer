// File operations deliberately reject link ancestors, including macOS /var.
// Normalize only the test workspace root; production link checks stay strict.
pub fn tempdir() -> std::io::Result<tempfile::TempDir> {
    tempfile::tempdir_in(dunce::canonicalize(std::env::temp_dir())?)
}
