// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only preference bootstrap. This never enumerates or imports Story slots.
use std::{fs,io::{self,Write},path::{Path,PathBuf}};
use super::{MANIFEST,container_dir,parse_manifest};
pub(crate) mod policy;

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
fn copy_container(source:&Path,destination:&Path,name:&str)->io::Result<()>{
    let versions=directories(source)?;
    let latest=versions.iter().filter_map(|path|Some((path.file_name()?.to_str()?.strip_prefix('v')?.parse::<u64>().ok()?,path))).max_by_key(|(number,_)|*number);
    let Some((number,version))=latest else{return Ok(());};
    let manifest=version.join(MANIFEST);
    if !plain(&manifest)?.is_file()||plain(&manifest)?.len()>16384{return Err(bad("preference manifest limit"));}
    let bytes=fs::read(&manifest)?;
    if bytes.len()>16384{return Err(bad("preference manifest limit"));}
    let names=parse_manifest(&bytes).ok_or_else(||bad("invalid preference manifest"))?;
    if names.first().map(String::as_str)!=Some(name)||names.len()>34{return Err(bad("preference container identity mismatch"));}
    let mut total=0u64;
    for index in 0..names.len()-2{
        let metadata=plain(&version.join(index.to_string()))?;
        total=total.checked_add(metadata.len()).ok_or_else(||bad("preference size overflow"))?;
        if !metadata.is_file()||total>1024*1024{return Err(bad("preference container limit"));}
    }
    // The destination is a newly created run, before any title thread starts.
    // create_dir/create_new refuse reuse; the original versions remain untouched.
    fs::create_dir_all(destination)?;
    let target=destination.join(format!("v{number}"));fs::create_dir(&target)?;
    for index in 0..names.len()-2{copy_file(&version.join(index.to_string()),&target.join(index.to_string()),1024*1024)?;}
    copy_file(&manifest,&target.join(MANIFEST),16384)
}
pub(crate) fn seed(source_saves:&Path,target_saves:&Path,name:&str)->io::Result<()>{
    seed_inner(source_saves,target_saves,name,false)
}
pub(super) fn seed_once(source_saves:&Path,target_saves:&Path,name:&str)->io::Result<()>{
    seed_inner(source_saves,target_saves,name,true)
}
fn seed_inner(source_saves:&Path,target_saves:&Path,name:&str,preserve:bool)->io::Result<()>{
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
        assert_eq!(second.containers().iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["Preferences"]);
        assert_eq!(read(&provider.container("Player"), None).unwrap()[0].1, b"solo mission");
        assert_eq!(read(&provider.container("Preferences"), None).unwrap()[0].1, b"solo keys");
        assert!(policy.provider(0x98765432).is_none());
        assert!(policy.settings_file(0x98765432).is_none());
    }

    #[test]
    fn persistent_preference_policy_rejects_paths_duplicates_and_relative_roots() {
        let fixture = Scratch::new();
        for text in ["1234ABCD:../Player", "1234ABCD:Preferences;1234abcd:Preferences", "12:Preferences"] {
            assert!(policy::Policy::new(fixture.0.clone(), text).is_err());
        }
        assert!(policy::Policy::new("relative".into(), "1234ABCD:Preferences").is_err());
    }
}
