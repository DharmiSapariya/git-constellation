use clap::Parser;
use git_constellation::cli::Cli;

#[test]
fn explain_requires_a_valid_local_lookup() {
    for bad in ["/repo", "owner/", "a/b/c", ""] {
        assert!(Cli::try_parse_from(["constel", "explain", bad, "--from-file", "a.json"]).is_err());
    }
}
