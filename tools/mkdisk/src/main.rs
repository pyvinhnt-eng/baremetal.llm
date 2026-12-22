use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (image, size_mib, files, fs) = match mkdisk::parse_args_with_fs(&args) {
        Ok(parsed) => parsed,
        Err(err) => {
            eprintln!(
                "mkdisk: {err}\nusage: mkdisk <image> [--fs fat32|exfat] [--size-mib N] [--add <host-file> <guest-path>]..."
            );
            return ExitCode::from(2);
        }
    };
    let result = match fs {
        mkdisk::Fs::Fat32 => mkdisk::build_image(&image, size_mib, &files),
        mkdisk::Fs::Exfat => mkdisk::build_exfat_image(&image, size_mib, &files),
    };
    match result {
        Ok(summary) => {
            println!(
                "mkdisk: {} bytes={} spc={} clusters={} free={} files={}",
                image.display(),
                summary.size_bytes,
                summary.sectors_per_cluster,
                summary.total_clusters,
                summary.free_clusters,
                summary.files
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("mkdisk: {err}");
            ExitCode::FAILURE
        }
    }
}
