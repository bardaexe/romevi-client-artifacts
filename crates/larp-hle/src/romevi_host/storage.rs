// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Establish the save namespace before the title or any save provider starts.
use std::{sync::OnceLock,time::{SystemTime,UNIX_EPOCH}};
use larp_core::Config;
mod preferences;

static WORLD:OnceLock<String>=OnceLock::new();
pub(super) fn world()->Option<&'static str>{WORLD.get().map(String::as_str)}

fn scope(mode:Option<&str>,world:Option<&str>)->Result<Option<String>,String>{
    match mode {
        None=>Ok(None),
        Some("free-roam")=>world.filter(|value|value.len()==32&&value.bytes().all(|c|c.is_ascii_hexdigit())).map(|value|Some(value.to_ascii_lowercase())).ok_or_else(||"online play requires ROMEVI_SERVER_WORLD (32 hexadecimal characters)".into()),
        Some(_)=>Err("ROMEVI_GAME_MODE must be free-roam".into()),
    }
}

pub fn prepare(config:&mut Config)->Result<(),String>{
    crate::modules::xgamesave::preferences::policy::configure()?;
    let mode=std::env::var("ROMEVI_GAME_MODE").ok();let identity=std::env::var("ROMEVI_SERVER_WORLD").ok();
    let Some(world)=scope(mode.as_deref(),identity.as_deref())? else{return Ok(());};
    if std::env::var("ROMEVI_ENABLED").as_deref()!=Ok("1"){return Err("online play requires the external framework".into());}
    let clock=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|error|error.to_string())?.as_nanos();
    let original=config.data_dir.clone();
    prepare_paths(config,&world,&format!("{}-{clock}",std::process::id()))?;
    if std::env::var_os("ROMEVI_PREFERENCES_DIR").is_none() {
      if let Some(policy)=std::env::var_os("ROMEVI_PREFERENCE_CONTAINERS"){
        let policy=policy.to_str().ok_or("preference policy is not UTF-8")?;
        preferences::seed(&original,&config.data_dir,policy)?;
      }
    }
    WORLD.set(world).map_err(|_|"storage context already initialized".to_owned())?;
    Ok(())
}

fn prepare_paths(config:&mut Config,world:&str,run:&str)->Result<(),String>{
    let parent=config.data_subdir(&format!("online/{world}/runs")).map_err(|error|error.to_string())?;
    let data=parent.join(run);
    // create_dir, not create_dir_all: an existing run is never reused as input.
    std::fs::create_dir(&data).map_err(|error|format!("creating fresh online save data: {error}"))?;
    // Shader/pipeline artifacts are content-addressed derived data, shared
    // between modes and worlds. Only player saves need a fresh namespace.
    config.data_dir=data;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_keeps_original_namespace_and_online_requires_canonical_scope(){
        assert_eq!(scope(None,None),Ok(None));assert!(scope(Some("story"),None).is_err());
        assert!(scope(Some("free-roam"),None).is_err());assert!(scope(Some("free-roam"),Some("../story")).is_err());
        assert_eq!(scope(Some("free-roam"),Some(&"A".repeat(32))),Ok(Some("a".repeat(32))));
    }

    #[test]
    fn online_keeps_warm_cache_and_does_not_read_single_player_saves(){
        // Given an offline save and a warmed derived cache in a private fixture.
        struct Scratch(std::path::PathBuf);
        impl Drop for Scratch{
            fn drop(&mut self){
                // This path was resolved and checked under the temporary
                // directory immediately after its exclusive creation below.
                if let Err(error)=std::fs::remove_dir_all(&self.0){eprintln!("storage fixture cleanup: {error}");}
            }
        }
        let parent=std::env::temp_dir().canonicalize().unwrap();
        let root=parent.join(format!("larp-storage-cache-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let root=root.canonicalize().unwrap();assert_eq!(root.parent(),Some(parent.as_path()));
        let scratch=Scratch(root);
        let story=scratch.0.join("story");let cache=scratch.0.join("cache");
        std::fs::create_dir(&story).unwrap();std::fs::create_dir(&cache).unwrap();
        std::fs::write(story.join("save"),b"solo profile").unwrap();
        std::fs::write(cache.join("warm-pipeline"),b"derived blob").unwrap();
        let mut config=Config{data_dir:story.clone(),cache_dir:cache.clone(),..Config::default()};
        // When starting a fresh online run.
        prepare_paths(&mut config,&"a".repeat(32),"run-one").unwrap();
        // Then saves are fresh, and the same warmed cache remains available.
        assert_eq!(config.cache_dir,cache);
        assert_eq!(std::fs::read(config.cache_dir.join("warm-pipeline")).unwrap(),b"derived blob");
        assert_ne!(config.data_dir,story);
        assert!(std::fs::read_dir(&config.data_dir).unwrap().next().is_none());
        assert_eq!(std::fs::read(story.join("save")).unwrap(),b"solo profile");
    }
}
