// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only preference bootstrap. This never enumerates or imports Story slots.
use std::{fs,io::{self,Write},path::{Path,PathBuf}};
use super::{BLOB_COUNT,MANIFEST,container_dir,parse_manifest};
mod numbers;
pub(crate) mod policy;
use numbers::holds_only;

fn bad(message:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,message)}
pub(crate) fn plain(path:&Path)->io::Result<fs::Metadata>{
    let metadata=fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {use std::os::windows::fs::MetadataExt;if metadata.file_attributes()&0x400!=0{return Err(bad("redirected preference path"));}}
    if metadata.file_type().is_symlink(){return Err(bad("redirected preference path"));}
    Ok(metadata)
}
fn directories(root:&Path)->io::Result<Vec<PathBuf>>{
    if !plain(root)?.is_dir(){return Err(bad("preference directory expected"));}
    let mut result=Vec::new();
    for entry in fs::read_dir(root)?{
        let path=entry?.path();
        if plain(&path)?.is_dir(){result.push(path);}
        if result.len()>64{return Err(bad("preference directory limit"));}
    }
    Ok(result)
}
pub(crate) fn copy_file(source:&Path,destination:&Path,limit:u64)->io::Result<()>{
    let metadata=plain(source)?;
    if !metadata.is_file()||metadata.len()>limit{return Err(bad("preference file limit"));}
    let bytes=fs::read(source)?;
    if u64::try_from(bytes.len()).map_err(|_|bad("preference file limit"))?>limit{return Err(bad("preference file limit"));}
    let mut file=fs::OpenOptions::new().write(true).create_new(true).open(destination)?;
    file.write_all(&bytes)?;file.sync_data()
}
/// The newest version of a container, by its number. It only looks: `current` tidies up as it reads, and
/// the player's story is nothing of ours to tidy.
fn latest(source:&Path)->io::Result<Option<(u64,PathBuf)>>{
    Ok(directories(source)?.into_iter().filter_map(|path|Some((path.file_name()?.to_str()?.strip_prefix('v')?.parse::<u64>().ok()?,path))).max_by_key(|(number,_)|*number))
}
/// The most blobs a preference container has.
const BLOBS_MAX:usize=32;
/// The size of `layout::BLOB_COUNT`, a u32.
const BLOB_COUNT_BYTES:u64=4;
fn copy_container(source:&Path,destination:&Path,name:&str)->io::Result<()>{
    let Some((number,version))=latest(source)? else{return Ok(());};
    let manifest=version.join(MANIFEST);
    if !plain(&manifest)?.is_file()||plain(&manifest)?.len()>16384{return Err(bad("preference manifest limit"));}
    let bytes=fs::read(&manifest)?;
    if bytes.len()>16384{return Err(bad("preference manifest limit"));}
    let kept=parse_manifest(&bytes).ok_or_else(||bad("invalid preference manifest"))?;
    let blobs=kept.blobs.len();
    if kept.name!=name||blobs>BLOBS_MAX{return Err(bad("preference container identity mismatch"));}
    // A version written since VODKA 0.9 also says how many blobs it has.
    let count=version.join(BLOB_COUNT);
    let counted=match plain(&count){Ok(_)=>true,Err(error) if error.kind()==io::ErrorKind::NotFound=>false,Err(error)=>return Err(error)};
    let mut total=0u64;
    for index in 0..blobs{
        let metadata=plain(&version.join(index.to_string()))?;
        total=total.checked_add(metadata.len()).ok_or_else(||bad("preference size overflow"))?;
        if !metadata.is_file()||total>1024*1024{return Err(bad("preference container limit"));}
    }
    // The destination is a newly created run, before any title thread starts.
    // create_dir/create_new refuse reuse; the original versions remain untouched.
    fs::create_dir_all(destination)?;
    let target=destination.join(format!("v{number}"));fs::create_dir(&target)?;
    for index in 0..blobs{copy_file(&version.join(index.to_string()),&target.join(index.to_string()),1024*1024)?;}
    if counted{copy_file(&count,&target.join(BLOB_COUNT),BLOB_COUNT_BYTES)?;}
    copy_file(&manifest,&target.join(MANIFEST),16384)
}
pub(crate) fn seed(source_saves:&Path,target_saves:&Path,name:&str)->io::Result<()>{
    seed_inner(source_saves,target_saves,name,false,None)
}
/// Whether a container's first blob is one the policy lets through.
type Accepts<'a>=&'a dyn Fn(&[u8])->bool;
/// Containers this small are looked into; a policy that names numbers means nothing larger.
const LOOKED_INTO_MAX:u64=64*1024;
fn seed_once(source_saves:&Path,target_saves:&Path,name:&str,accepts:Option<Accepts>)->io::Result<()>{
    seed_inner(source_saves,target_saves,name,true,accepts)
}
/// Whether the newest version of `container` is one `accepts` lets through. One that cannot be read is not.
fn passes(container:&Path,accepts:Accepts)->bool{
    let blob=||->io::Result<Option<Vec<u8>>>{
        let Some((_,version))=latest(container)? else{return Ok(None);};
        let blob=version.join("0");
        let metadata=plain(&blob)?;
        if !metadata.is_file()||metadata.len()>LOOKED_INTO_MAX{return Ok(None);}
        fs::read(blob).map(Some)
    };
    blob().ok().flatten().is_some_and(|blob|accepts(&blob))
}
/// Removes each kept container `name` under `saves` that `accepts` does not let through any more: the
/// title starts without it, as it did before anything was kept.
fn drop_unless(saves:&Path,name:&str,accepts:Accepts)->io::Result<()>{
    match plain(saves){Err(error) if error.kind()==io::ErrorKind::NotFound=>return Ok(()),Err(error)=>return Err(error),Ok(_)=>{}}
    for user in directories(saves)?{for service in directories(&user)?{
        let kept=container_dir(&service,name);
        match plain(&kept){Err(error) if error.kind()==io::ErrorKind::NotFound=>continue,Err(error)=>return Err(error),Ok(_)=>{}}
        if !passes(&kept,accepts){
            tracing::info!(name,"preferences: a kept container holds something it may not; it starts anew");
            fs::remove_dir_all(&kept)?;
        }
    }}
    Ok(())
}
fn seed_inner(source_saves:&Path,target_saves:&Path,name:&str,preserve:bool,accepts:Option<Accepts>)->io::Result<()>{
    if name.is_empty()||name.len()>96||!name.bytes().all(|byte|byte.is_ascii_alphanumeric()||matches!(byte,b'_'|b'-')){return Err(bad("invalid preference container name"));}
    match plain(source_saves){Err(error) if error.kind()==io::ErrorKind::NotFound=>return Ok(()),Err(error)=>return Err(error),Ok(_)=>{}}
    for user in directories(source_saves)?{for service in directories(&user)?{
        let source=container_dir(&service,name);
        match plain(&source){Err(error) if error.kind()==io::ErrorKind::NotFound=>continue,Err(error)=>return Err(error),Ok(_)=>{}}
        let relative=source.strip_prefix(source_saves).map_err(|_|bad("preference path escaped source"))?;
        let target=target_saves.join(relative);
        if preserve {
            match plain(&target){
                Ok(metadata) if metadata.is_dir() => {
                    if super::current_named(&target,name)?.is_none(){return Err(bad("incomplete persistent preferences"));}
                    continue;
                },
                Ok(_)=>return Err(bad("preference directory expected")),
                Err(error) if error.kind()==io::ErrorKind::NotFound=>{},
                Err(error)=>return Err(error),
            }
        }
        if accepts.is_some_and(|accepts|!passes(&source,accepts)){continue;}
        copy_container(&source,&target,name)?;
    }}
    Ok(())
}

#[cfg(test)]mod tests{
    use super::*;use super::super::{Source,commit};
    struct Scratch(PathBuf);
    impl Scratch{fn new()->Self{let parent=std::env::temp_dir().canonicalize().unwrap();let root=parent.join(format!("larp-preferences-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&root).unwrap();let root=root.canonicalize().unwrap();assert_eq!(root.parent(),Some(parent.as_path()));Self(root)}}
    impl Drop for Scratch{fn drop(&mut self){if let Err(error)=fs::remove_dir_all(&self.0){eprintln!("preference fixture cleanup: {error}");}}}
    #[test]fn preferences_survive_without_story_or_source_cleanup(){
        let fixture=Scratch::new();let source=fixture.0.join("source");let provider=source.join("user/service");fs::create_dir_all(&provider).unwrap();
        let preference=container_dir(&provider,"Preferences");fs::create_dir(&preference).unwrap();
        commit(&preference,1,"Preferences","",&[("data",Source::Data(b"old preference"))]).unwrap();
        commit(&preference,2,"Preferences","",&[("data",Source::Data(b"current preference"))]).unwrap();
        let story=container_dir(&provider,"Player");fs::create_dir(&story).unwrap();commit(&story,1,"Player","",&[("data",Source::Data(b"solo progress"))]).unwrap();
        let target=fixture.0.join("run");seed(&source,&target,"Preferences").unwrap();
        assert_eq!(fs::read(container_dir(&target.join("user/service"),"Preferences").join("v2/0")).unwrap(),b"current preference");
        assert!(!container_dir(&target.join("user/service"),"Player").exists());
        assert_eq!(fs::read(preference.join("v1/0")).unwrap(),b"old preference");
        assert_eq!(fs::read(story.join("v1/0")).unwrap(),b"solo progress");
        assert!(seed(&source,&target,"../Player").is_err());
    }

    #[test]
    fn fresh_online_runs_keep_settings_and_native_preferences_but_not_story() {
        use super::super::{Provider, read};
        let fixture = Scratch::new();
        let source = fixture.0.join("solo");
        let provider = Provider::open_with_preferences(&source.join("1234ABCD/saves"), Some("service"), None).unwrap();
        for (name, bytes) in [("Preferences", &b"solo keys"[..]), ("Player", &b"solo mission"[..])] {
            let container = provider.container(name);
            fs::create_dir(&container.dir).unwrap();
            commit(&container.dir, 1, name, "", &[("data", Source::Data(bytes))]).unwrap();
        }
        fs::write(source.join("1234ABCD/settings.ini"), b"initial F10").unwrap();
        let policy = policy::Policy::new(fixture.0.join("preferences"), "1234ABCD:Preferences").unwrap();
        policy.bootstrap(Some(&source)).unwrap();
        let settings = policy.settings_file(0x1234abcd).unwrap();
        assert_eq!(fs::read(&settings).unwrap(), b"initial F10");

        let first = Provider::open_with_preferences(&fixture.0.join("run-one/saves"), Some("service"), policy.provider(0x1234abcd)).unwrap();
        assert_eq!(read(&first.container("Preferences"), None).unwrap()[0].1, b"solo keys");
        assert!(read(&first.container("Player"), None).is_err());
        let preferences = first.container("Preferences");
        commit(&preferences.dir, 2, "Preferences", "", &[("data", Source::Data(b"updated keys"))]).unwrap();
        fs::write(&settings, b"changed F10").unwrap();
        let story = first.container("Player");
        fs::create_dir(&story.dir).unwrap();
        commit(&story.dir, 1, "Player", "", &[("data", Source::Data(b"online ephemeral"))]).unwrap();

        // A restart must not seed old Solo preferences over changes made online.
        policy.bootstrap(Some(&source)).unwrap();
        let second = Provider::open_with_preferences(&fixture.0.join("run-two/saves"), Some("service"), policy.provider(0x1234abcd)).unwrap();
        assert_eq!(fs::read(policy.settings_file(0x1234abcd).unwrap()).unwrap(), b"changed F10");
        assert_eq!(read(&second.container("Preferences"), None).unwrap()[0].1, b"updated keys");
        assert!(read(&second.container("Player"), None).is_err());
        assert_eq!(second.summaries().iter().map(|kept| kept.name.as_str()).collect::<Vec<_>>(), ["Preferences"]);
        assert_eq!(read(&provider.container("Player"), None).unwrap()[0].1, b"solo mission");
        assert_eq!(read(&provider.container("Preferences"), None).unwrap()[0].1, b"solo keys");
        assert!(policy.provider(0x98765432).is_none());
        assert!(policy.settings_file(0x98765432).is_none());
    }

    #[test]
    fn persistent_preference_policy_rejects_paths_duplicates_and_relative_roots() {
        let fixture = Scratch::new();
        for text in ["1234ABCD:../Player", "1234ABCD:Preferences;1234abcd:Preferences", "12:Preferences", "1234ABCD:Player=", "1234ABCD:Player=1,x", "1234ABCD:Player=1;1234ABCD:Player"] {
            assert!(policy::Policy::new(fixture.0.clone(), text).is_err());
        }
        assert!(policy::Policy::new("relative".into(), "1234ABCD:Preferences").is_err());
    }

    const AGREED: &str = "1234ABCD:Preferences;1234ABCD:Player=190,200,1120";

    /// The player's agreement as a container `Player`, with `more` in it.
    fn player(provider: &super::super::Provider, version: u64, more: &[(u32, u32)]) {
        let pairs: Vec<_> = [(190, 28), (200, 3072)].into_iter().chain(more.iter().copied()).collect();
        let container = provider.container("Player");
        fs::create_dir_all(&container.dir).unwrap();
        commit(&container.dir, version, "Player", "", &[("data", Source::Data(&numbers::tests::list(&pairs)))]).unwrap();
    }

    #[test]
    fn what_the_player_agreed_to_online_is_there_at_the_next_online_start() {
        use super::super::{Provider, read};
        let fixture = Scratch::new();
        let policy = policy::Policy::new(fixture.0.join("preferences"), AGREED).unwrap();
        let start = |run: &str| {
            policy.bootstrap(None).unwrap();
            Provider::open_with_preferences(&fixture.0.join(run).join("saves"), Some("service"), policy.provider(0x1234abcd)).unwrap()
        };
        let first = start("one");
        assert!(read(&first.container("Player"), None).is_err(), "the page comes");
        player(&first, 1, &[(1120, 0)]);
        for run in ["two", "three"] {
            let next = start(run);
            let kept = read(&next.container("Player"), None).unwrap();
            assert_eq!(kept[0].1, numbers::tests::list(&[(190, 28), (200, 3072), (1120, 0)]));
        }
        // Something of a session got into it: it is not kept, and the page comes again.
        player(&start("four"), 2, &[(77, 5)]);
        assert!(read(&start("five").container("Player"), None).is_err());
    }

    #[test]
    fn a_story_supplies_the_agreement_alone_or_nothing_and_stays_as_it_is() {
        use super::super::{Provider, read};
        for (more, taken) in [(&[][..], true), (&[(77, 5)][..], false)] {
            let fixture = Scratch::new();
            let source = fixture.0.join("solo");
            let story = Provider::open_with_preferences(&source.join("1234ABCD/saves"), Some("service"), None).unwrap();
            player(&story, 3, &[(77, 1)]);
            // An older version beside it, as a run that was cut off leaves it.
            let old = story.container("Player").dir;
            fs::rename(old.join("v3"), old.join("v2")).unwrap();
            player(&story, 3, more);
            fs::create_dir_all(old.join("v2")).unwrap();
            let policy = policy::Policy::new(fixture.0.join("preferences"), AGREED).unwrap();
            policy.bootstrap(Some(&source)).unwrap();
            let online = Provider::open_with_preferences(&fixture.0.join("run/saves"), Some("service"), policy.provider(0x1234abcd)).unwrap();
            assert_eq!(read(&online.container("Player"), None).is_ok(), taken);
            assert!(old.join("v2").is_dir() && old.join("v3/0").is_file(), "the story's folder is only read");
        }
    }
}
