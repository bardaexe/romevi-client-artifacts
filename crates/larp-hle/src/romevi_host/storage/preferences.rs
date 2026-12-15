// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Launcher policy names preference containers; no title-specific names here.
use std::{fs,path::Path};
use crate::modules::xgamesave::preferences;
struct Preference{title:u32,container:String}
fn parse(text:&str)->Result<Vec<Preference>,String>{
    if text.len()>1024{return Err("preference policy exceeds limit".into());}
    if text.is_empty(){return Ok(Vec::new());}
    let mut result=Vec::new();
    for entry in text.split(';'){
        let (title,container)=entry.split_once(':').ok_or("invalid preference policy")?;
        if title.len()!=8||!title.bytes().all(|byte|byte.is_ascii_hexdigit())||container.is_empty()||container.len()>96||!container.bytes().all(|byte|byte.is_ascii_alphanumeric()||matches!(byte,b'_'|b'-')){return Err("invalid preference policy".into());}
        let title=u32::from_str_radix(title,16).map_err(|error|error.to_string())?;
        if result.iter().any(|item:&Preference|item.title==title&&item.container==container){return Err("duplicate preference policy".into());}
        result.push(Preference{title,container:container.into()});if result.len()>8{return Err("preference policy exceeds limit".into());}
    }
    Ok(result)
}
pub(super) fn seed(source:&Path,target:&Path,text:&str)->Result<(),String>{
    let policy=parse(text)?;let mut titles=std::collections::BTreeSet::new();
    for item in policy{
        let source=source.join(format!("{:08X}",item.title));let target=target.join(format!("{:08X}",item.title));
        preferences::seed(&source.join("saves"),&target.join("saves"),&item.container).map_err(|error|format!("copying native preferences: {error}"))?;
        if titles.insert(item.title){
            let settings=source.join("settings.ini");
            match preferences::plain(&settings){
                Err(error) if error.kind()==std::io::ErrorKind::NotFound=>{},
                Err(error)=>return Err(error.to_string()),
                Ok(_)=>{fs::create_dir_all(&target).map_err(|error|error.to_string())?;preferences::copy_file(&settings,&target.join("settings.ini"),256*1024).map_err(|error|error.to_string())?;},
            }
        }
    }
    Ok(())
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn preference_policy_is_explicit_bounded_and_cannot_name_paths(){
        assert!(parse("").unwrap().is_empty());let policy=parse("1234ABCD:Preferences").unwrap();assert_eq!(policy[0].title,0x1234abcd);assert_eq!(policy[0].container,"Preferences");
        for invalid in ["../:Player","1234abcd:../Player","1234abcd:Preferences;1234ABCD:Preferences","1234abcd:Preferences/Player"]{assert!(parse(invalid).is_err());}
    }
}
