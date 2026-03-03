mod converter;
mod downloader;
mod models;

use clap::Parser;
use indicatif::{ProgressBar, ProgressStyle};
use std::fs;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "sb2ofmd",
    about = "Convert Scrapbox JSON export to Obsidian vault"
)]
struct Cli {
    #[arg(short, long, name = "input-file")]
    input_file: PathBuf,

    #[arg(short, long, name = "output-dir", default_value = "output")]
    output_dir: PathBuf,

    /// Skip image downloading (offline mode)
    #[arg(long, default_value_t = false)]
    skip_download: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    println!("📖 Reading JSON: {}", cli.input_file.display());
    let json_str = fs::read_to_string(&cli.input_file)?;
    let export: models::ScrapboxExport = serde_json::from_str(&json_str)?;
    let exported_date = chrono::DateTime::from_timestamp(export.exported, 0)
        .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_else(|| "unknown".to_string());
    println!(
        "  Found {} pages in {} project (exported: {})",
        export.pages.len(),
        export.display_name,
        exported_date
    );

    fs::create_dir_all(&cli.output_dir)?;
    let attachments_dir = cli.output_dir.join("Attachments");
    fs::create_dir_all(&attachments_dir)?;

    // show progress
    let pb = ProgressBar::new(export.pages.len() as u64);
    pb.set_style(
        ProgressStyle::with_template(
            "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} {msg}",
        )
        .unwrap()
        .progress_chars("█▒░"),
    );

    let download_images = !cli.skip_download;
    let mut success_count = 0u64;
    let mut error_count = 0u64;

    for page in &export.pages {
        pb.set_message(page.title.clone());

        let md_content = converter::convert_page(
            &page.title,
            page.created,
            page.updated,
            &page.lines,
            &attachments_dir,
            download_images,
        );

        let filename = format!("{}.md", converter::sanitize_filename(&page.title));
        let filepath = cli.output_dir.join(&filename);

        match fs::write(&filepath, &md_content) {
            Ok(_) => success_count += 1,
            Err(e) => {
                eprintln!("⚠️  Error writing {}: {}", filename, e);
                error_count += 1;
            }
        }

        pb.inc(1);
    }

    pb.finish_with_message("Done!");
    println!("\n✅ Converted: {} pages", success_count);
    if error_count > 0 {
        println!("⚠️  Errors: {} pages", error_count);
    }
    println!("📁 Output: {}", cli.output_dir.display());
    println!("🖼️  Attachments: {}", attachments_dir.display());

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_default_output() {
        // `--input-file` のみ指定された場合
        let args = vec!["sb2ofmd", "--input-file", "test.json"];
        let cli = Cli::try_parse_from(args).unwrap();

        assert_eq!(cli.input_file, PathBuf::from("test.json"));
        assert_eq!(cli.output_dir, PathBuf::from("output")); // デフォルト値の確認
        assert_eq!(cli.skip_download, false); // デフォルト値の確認
    }

    #[test]
    fn test_cli_explicit_output() {
        // `--output-dir` を明示的に指定した場合
        let args = vec![
            "sb2ofmd",
            "--input-file",
            "test.json",
            "--output-dir",
            "custom_dir",
        ];
        let cli = Cli::try_parse_from(args).unwrap();

        assert_eq!(cli.input_file, PathBuf::from("test.json"));
        assert_eq!(cli.output_dir, PathBuf::from("custom_dir"));
        assert_eq!(cli.skip_download, false);
    }

    #[test]
    fn test_cli_skip_download() {
        // `--skip-download` を指定した場合
        let args = vec!["sb2ofmd", "--input-file", "test.json", "--skip-download"];
        let cli = Cli::try_parse_from(args).unwrap();

        assert_eq!(cli.input_file, PathBuf::from("test.json"));
        assert_eq!(cli.output_dir, PathBuf::from("output"));
        assert_eq!(cli.skip_download, true);
    }
}
