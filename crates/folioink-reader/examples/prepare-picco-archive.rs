//! Stage the one large archive that Picco should open first.
use folioink_reader::document::prepare_picco_archive;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [source, library] = args.as_slice() else {
        return Err("usage: prepare-picco-archive BOOK.fb2.zip LIBRARY".into());
    };
    let path = library.join(".index/last-fb2.cache");
    prepare_picco_archive(source, &path)?;
    println!("{}", path.display());
    Ok(())
}
