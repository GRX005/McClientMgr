/*
    This file is part of the McClientMgr project, licensed under the
    GNU General Public License v3.0

    Copyright (C) 2026 _1ms (GRX005)

    This program is free software: you can redistribute it and/or modify
    it under the terms of the GNU General Public License as published by
    the Free Software Foundation, either version 3 of the License, or
    (at your option) any later version.

    This program is distributed in the hope that it will be useful,
    but WITHOUT ANY WARRANTY; without even the implied warranty of
    MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
    GNU General Public License for more details.

    You should have received a copy of the GNU General Public License
    along with this program. If not, see <https://www.gnu.org/licenses/>.
*/

use crate::DlMgr;
use crate::DlMgr::{DlHandles, FileType, dlFile};
use anyhow::Result;
use indicatif::ProgressBar;
use reqwest::Client;
use serde_json::Value;
use std::io::{Write, stdin, stdout};
use std::sync::Arc;
use std::{env, fs};
use tokio::sync::Semaphore;

pub async fn makeFolders() -> Result<()> {
    tokio::task::spawn_blocking(|| {
        fs::create_dir_all("libraries")?;
        fs::create_dir_all("natives")?;
        fs::create_dir_all("assets/indexes")?;
        fs::create_dir_all("assets/objects")?;

        for i in 0u8..=255 {
            fs::create_dir_all(format!("assets/objects/{:02x}", i))?;
        }

        Ok(())
    }).await?
}

pub async fn getAssets(client: &Client, downloaders: &mut DlHandles, semaphore: &Arc<Semaphore>, pb: &ProgressBar) -> Result<()> {
    let entry = tokio::fs::read_dir("assets/indexes/").await?.next_entry().await?.unwrap();
    let ass = tokio::fs::read_to_string(entry.path()).await?;

    let json: Value = serde_json::from_str(&ass)?;
    let objs = json["objects"].as_object().unwrap();

    let total_assets_size: u64 = objs.values().map(|obj| obj["size"].as_u64().unwrap_or(0)).sum();
    pb.inc_length(total_assets_size);

    for obj in objs.values() {
        let obj_hash = obj["hash"].as_str().unwrap();
        let url = format!("https://resources.download.minecraft.net/{}/{}", &obj_hash[..2], obj_hash);
        downloaders.push(tokio::spawn(dlFile(client.clone(), url, FileType::Asset, semaphore.clone(), pb.clone())))
    }
    Ok(())
}

pub fn getVer(verList: &Value)->Result<String> {
    loop {
        print!("Version to download (latest): ");
        stdout().flush()?;
        let mut input = String::new();
        stdin().read_line(&mut input)?;
        input = input.trim().to_string();
        if !input.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-') {
            println!("Invalid character!");
            continue;
        }

        println!("Getting version information...");
        if let Some(v) = DlMgr::extractVersionInfo(verList, input) {
            break Ok(v);
        }
        println!("Invalid version.");
    }
}

pub fn getLibraries(client: &Client, downloaders: &mut DlHandles, semaphore: &Arc<Semaphore>, pb: &ProgressBar, json: &Value) {
    let libraries = json["libraries"].as_array().unwrap();

    for lib in libraries {
        let art = &lib["downloads"]["artifact"];
        let url = art["url"].as_str().unwrap().to_string();
        let libSize = art["size"].as_u64().unwrap_or(0);

        if let Some(rules) = lib["rules"].as_array() {
            let skip = rules.iter().any(|rule| {
                (rule["action"] == "allow" && rule["os"]["name"]!=env::consts::OS) || (url.contains("windows-arm64") || url.contains("windows-x86"))
            });
            if skip {
                continue;
            }
        }
        pb.inc_length(libSize);
        let dl = tokio::spawn(dlFile(client.clone(), url, FileType::Lib, semaphore.clone(), pb.clone()));
        downloaders.push(dl);
    }
}