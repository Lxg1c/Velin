use anyhow::{Context, Result, ensure};
use disk_core::entry::FileEntry;
use disk_core::filesystem::{CreateFileOptions, EditableFilesystem, Filesystem};
use fs_mac::hfsplus::{HfsPlusFilesystem, create_blank_hfsplus};
use std::io::{Cursor, Write};
use std::{env, fs, path::Path};

const APP: &str = "Velin.app";
const DEST: &[u8] = b"/Applications";

fn directory(fs: &mut dyn EditableFilesystem, parent: &FileEntry, name: &str) -> Result<FileEntry> {
    let dir = fs.create_directory(parent, name, &Default::default())?;
    fs.set_permissions(&dir, 0o755)?;
    Ok(dir)
}
fn member(
    fs: &mut dyn EditableFilesystem,
    parent: &FileEntry,
    name: &str,
    data: &[u8],
    mode: u32,
) -> Result<FileEntry> {
    let options = if name == "Applications" {
        CreateFileOptions {
            os_type: Some(*b"slnk"),
            os_creator: Some(*b"rhap"),
            ..Default::default()
        }
    } else {
        CreateFileOptions::default()
    };
    let entry = fs.create_file(
        parent,
        name,
        &mut Cursor::new(data),
        data.len() as u64,
        &options,
    )?;
    fs.set_permissions(&entry, mode)?;
    Ok(entry)
}
fn verify(fs: &mut dyn Filesystem, path: &str, mode: u32, bytes: Option<&[u8]>) -> Result<()> {
    let mut entry = fs.root()?;
    for part in path.split('/') {
        entry = fs
            .list_directory(&entry)?
            .into_iter()
            .find(|f| f.name == part)
            .context("entry missing")?;
    }
    ensure!(
        entry.mode == Some(mode),
        "{path}: {:o} instead of {:o}",
        entry.mode.unwrap_or(0),
        mode
    );
    if let Some(data) = bytes {
        ensure!(
            fs.read_file(&entry, data.len() + 1)? == data,
            "{path}: changed content"
        );
    }
    println!("{mode:o} {path}");
    Ok(())
}

// The library sets permission bits but preserves the file type. Apple's TN1150
// specifies a symlink as a catalog file with BSD S_IFLNK, slnk/rhap and the
// UTF-8 destination in the data fork. Change just that verified file type.
fn finish_symlink(raw: &mut [u8], id: u32) -> Result<()> {
    let read = |s: &[u8]| u32::from_be_bytes(s[..4].try_into().unwrap()) as usize;
    let vh = &raw[1024..1536];
    let bsize = read(&vh[40..]);
    let first = read(&vh[288..]) * bsize;
    let length = read(&vh[292..]) * bsize;
    let cat = &mut raw[first..first + length];
    let mut key = Vec::from([0, 30, 0, 0, 0, 2, 0, 12]);
    key.extend("Applications".encode_utf16().flat_map(u16::to_be_bytes));
    key.extend([0, 2]);
    let hits: Vec<_> = cat
        .windows(key.len())
        .enumerate()
        .filter(|(_, r)| *r == key)
        .map(|(i, _)| i + key.len() - 2)
        .collect();
    ensure!(hits.len() == 1, "ambiguous Applications entry");
    let rec = &mut cat[hits[0]..];
    ensure!(
        read(&rec[8..]) == id as usize && &rec[48..56] == b"slnkrhap",
        "symlink identity mismatch"
    );
    ensure!(
        rec[42..44] == 0o100777u16.to_be_bytes(),
        "placeholder not 100777"
    );
    rec[42..44].copy_from_slice(&0o120777u16.to_be_bytes());
    Ok(())
}
// A single raw HFS+ partition, without GPT/APM. udif's writer defaults to
// a device image and puts the number of runs in the partition descriptor.
// Use the single-partition metadata from libdmg-hfsplus instead, and request
// a 520-sector decompression buffer for a maximum 512-sector zlib chunk.
fn describe_partition(dmg: &mut Vec<u8>) -> Result<()> {
    let mut hdr = udif::KolyHeader::read(&mut Cursor::new(dmg.as_slice()))?;
    let offset = hdr.plist_offset as usize;
    let mut plist = plist::Value::from_reader(Cursor::new(
        &dmg[offset..offset + hdr.plist_length as usize],
    ))?;
    let blk = &mut plist
        .as_dictionary_mut()
        .unwrap()
        .get_mut("resource-fork")
        .unwrap()
        .as_dictionary_mut()
        .unwrap()
        .get_mut("blkx")
        .unwrap()
        .as_array_mut()
        .unwrap()[0];
    let plist::Value::Data(mish) = blk.as_dictionary_mut().unwrap().get_mut("Data").unwrap() else {
        anyhow::bail!("missing block data")
    };
    ensure!(&mish[0..4] == b"mish", "bad partition metadata");
    mish[32..36].copy_from_slice(&0x208u32.to_be_bytes());
    mish[36..40].copy_from_slice(&0xfffffffeu32.to_be_bytes());
    dmg.truncate(offset);
    plist::to_writer_xml(&mut *dmg, &plist)?;
    hdr.plist_length = (dmg.len() - offset) as u64;
    hdr.image_variant = 2;
    hdr.segment_id[..4].copy_from_slice(&hdr.master_checksum[..4]);
    hdr.segment_id[4..8].copy_from_slice(&hdr.data_checksum[..4]);
    hdr.segment_id[8..].copy_from_slice(&hdr.data_fork_length.to_be_bytes());
    hdr.write(dmg)?;
    Ok(())
}
fn pack(src: &Path, out: &Path) -> Result<()> {
    let binary = fs::read(src.join("Contents/MacOS/Velin"))?;
    let plist = fs::read(src.join("Contents/Info.plist"))?;
    let icon = fs::read(src.join("Contents/Resources/Velin.icns"))?;
    let mib = 1024 * 1024;
    let size = (binary.len() + plist.len() + icon.len() + 8 * mib).next_multiple_of(mib);
    let mut raw = create_blank_hfsplus(size as u64, 4096, "Velin", false);
    let id = {
        let mut vol = HfsPlusFilesystem::open(Cursor::new(raw.as_mut_slice()), 0)?;
        vol.prepare_for_edit()?;
        let root = vol.root()?;
        vol.set_permissions(&root, 0o755)?;
        let app = directory(&mut vol, &root, APP)?;
        let contents = directory(&mut vol, &app, "Contents")?;
        let macos = directory(&mut vol, &contents, "MacOS")?;
        let resources = directory(&mut vol, &contents, "Resources")?;
        member(&mut vol, &contents, "Info.plist", &plist, 0o644)?;
        member(&mut vol, &resources, "Velin.icns", &icon, 0o644)?;
        member(&mut vol, &macos, "Velin", &binary, 0o755)?;
        let link = member(&mut vol, &root, "Applications", DEST, 0o777)?;
        vol.sync_metadata()?;
        link.location as u32
    };
    finish_symlink(&mut raw, id)?;
    let mut dmg = Vec::new();
    let mut writer = udif::DmgWriter::new(Cursor::new(&mut dmg))
        .compression(udif::CompressionMethod::Zlib)
        .chunk_size(256 * 1024)
        .compression_level(6);
    writer.add_partition("Velin (Apple_HFS : 0)", &raw)?;
    writer.finish()?;
    describe_partition(&mut dmg)?;
    let mut reader = udif::DmgReader::new(Cursor::new(&dmg))?;
    let reopened = reader.decompress_main_partition()?;
    ensure!(reopened == raw, "UDIF failed round-trip");
    let mut fs = HfsPlusFilesystem::open(Cursor::new(reopened), 0)?;
    let result = fs.fsck().context("fsck unavailable")??;
    ensure!(result.is_clean(), "fsck errors: {:?}", result.errors);
    println!("fsck ok; warnings {:?}", result.warnings);
    for path in [
        "Velin.app",
        "Velin.app/Contents",
        "Velin.app/Contents/MacOS",
        "Velin.app/Contents/Resources",
    ] {
        verify(&mut fs, path, 0o40755, None)?;
    }
    verify(
        &mut fs,
        "Velin.app/Contents/Info.plist",
        0o100644,
        Some(&plist),
    )?;
    verify(
        &mut fs,
        "Velin.app/Contents/Resources/Velin.icns",
        0o100644,
        Some(&icon),
    )?;
    verify(
        &mut fs,
        "Velin.app/Contents/MacOS/Velin",
        0o100755,
        Some(&binary),
    )?;
    verify(&mut fs, "Applications", 0o120777, Some(DEST))?;
    let mut f = fs::File::create_new(out)?;
    f.write_all(&dmg)?;
    f.sync_all()?;
    println!("{} bytes written to {}", dmg.len(), out.display());
    Ok(())
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().collect();
    ensure!(
        args.len() == 3,
        "pack-velin path/to/Velin.app path/to/Velin-macOS.dmg"
    );
    pack(Path::new(&args[1]), Path::new(&args[2]))
}
