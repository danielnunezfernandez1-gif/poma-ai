use poma_ai_lib::chat::{build_poma_tools, ChatService, DEFAULT_SYSTEM_PROMPT};
use poma_ai_lib::db::Database;
use poma_ai_lib::files::FilesService;
use poma_ai_lib::guardian::GuardianEngine;
use poma_ai_lib::providers::registry::ProviderRegistry;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn setup_env() -> (tempfile::TempDir, Arc<Database>, Arc<GuardianEngine>, Arc<FilesService>, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open(&dir.path().join("perf.sqlite")).unwrap());
    let guardian = Arc::new(GuardianEngine::new(db.clone(), dir.path()).unwrap());
    let files = Arc::new(FilesService::new(db.clone(), guardian.clone()));
    let work = dir.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    files.authorize_folder(work.to_str().unwrap(), "Work", false).unwrap();
    (dir, db, guardian, files, work)
}

#[test]
fn test_real_batch_operations_and_before_after_timings() {
    // 1. Move 1 file (sequential single move vs batch)
    {
        let (_dir, db, guardian, files, work) = setup_env();
        let dst_dir = work.join("dest1");
        std::fs::create_dir_all(&dst_dir).unwrap();
        let src = work.join("single.txt");
        let dst = dst_dir.join("single.txt");
        std::fs::write(&src, "uno-real").unwrap();

        let t0 = Instant::now();
        let auth = files.request_move_file(src.to_str().unwrap(), dst.to_str().unwrap()).unwrap();
        guardian.approve_authorization_with_scope(&auth.id, &auth.operation_hash, true).unwrap();
        files.execute_move_file(&auth.id, src.to_str().unwrap(), dst.to_str().unwrap()).unwrap();
        let elapsed_us = t0.elapsed().as_micros();

        assert!(!src.exists());
        assert_eq!(std::fs::read_to_string(&dst).unwrap(), "uno-real");
        println!(
            "AFTER move_1: total={}us ({:.2}ms) | auth_modals=1 | audit_rows={}",
            elapsed_us,
            elapsed_us as f64 / 1000.0,
            db.list_audit_logs(100).unwrap().len()
        );
    }

    // 2. Move 3 files (batched single auth)
    {
        let (_dir, db, guardian, files, work) = setup_env();
        let dst_dir = work.join("dest3");
        std::fs::create_dir_all(&dst_dir).unwrap();
        let mut sources = Vec::new();
        for i in 0..3 {
            let p = work.join(format!("m3_{i}.txt"));
            std::fs::write(&p, format!("m3-payload-{i}")).unwrap();
            sources.push(p.to_string_lossy().into_owned());
        }

        let t0 = Instant::now();
        let auth = files.request_batch_move(&sources, dst_dir.to_str().unwrap(), false).unwrap();
        guardian.approve_authorization_with_scope(&auth.id, &auth.operation_hash, true).unwrap();
        let res = files.execute_batch_move(&auth.id, &sources, dst_dir.to_str().unwrap(), false).unwrap();
        let elapsed_us = t0.elapsed().as_micros();

        assert_eq!(res.processed.len(), 3);
        for i in 0..3 {
            assert!(!work.join(format!("m3_{i}.txt")).exists());
            assert_eq!(
                std::fs::read_to_string(dst_dir.join(format!("m3_{i}.txt"))).unwrap(),
                format!("m3-payload-{i}")
            );
        }
        println!(
            "AFTER batch_move_3: total={}us ({:.2}ms) | val_ms={} | exec_ms={} | auth_modals=1 | audit_rows={}",
            elapsed_us,
            elapsed_us as f64 / 1000.0,
            res.validation_ms,
            res.execution_ms,
            db.list_audit_logs(100).unwrap().len()
        );
    }

    // 3. Move 10 files (batched single auth)
    {
        let (_dir, db, guardian, files, work) = setup_env();
        let dst_dir = work.join("dest10");
        std::fs::create_dir_all(&dst_dir).unwrap();
        let mut sources = Vec::new();
        for i in 0..10 {
            let p = work.join(format!("m10_{i}.txt"));
            std::fs::write(&p, format!("m10-payload-{i}")).unwrap();
            sources.push(p.to_string_lossy().into_owned());
        }

        let t0 = Instant::now();
        let auth = files.request_batch_move(&sources, dst_dir.to_str().unwrap(), false).unwrap();
        guardian.approve_authorization_with_scope(&auth.id, &auth.operation_hash, true).unwrap();
        let res = files.execute_batch_move(&auth.id, &sources, dst_dir.to_str().unwrap(), false).unwrap();
        let elapsed_us = t0.elapsed().as_micros();

        assert_eq!(res.processed.len(), 10);
        for i in 0..10 {
            assert!(!work.join(format!("m10_{i}.txt")).exists());
            assert_eq!(
                std::fs::read_to_string(dst_dir.join(format!("m10_{i}.txt"))).unwrap(),
                format!("m10-payload-{i}")
            );
        }
        println!(
            "AFTER batch_move_10: total={}us ({:.2}ms) | val_ms={} | exec_ms={} | auth_modals=1 | audit_rows={}",
            elapsed_us,
            elapsed_us as f64 / 1000.0,
            res.validation_ms,
            res.execution_ms,
            db.list_audit_logs(100).unwrap().len()
        );
    }

    // 4. Copy multiple files (3 and 10) — originals MUST remain intact
    for count in [3usize, 10usize] {
        let (_dir, _db, guardian, files, work) = setup_env();
        let dst_dir = work.join(format!("copy_{count}"));
        std::fs::create_dir_all(&dst_dir).unwrap();
        let mut sources = Vec::new();
        for i in 0..count {
            let p = work.join(format!("c_{i}.txt"));
            std::fs::write(&p, format!("copy-{i}")).unwrap();
            sources.push(p.to_string_lossy().into_owned());
        }

        let t0 = Instant::now();
        let auth = files.request_batch_copy(&sources, dst_dir.to_str().unwrap(), false).unwrap();
        guardian.approve_authorization(&auth.id, &auth.operation_hash).unwrap();
        let res = files.execute_batch_copy(&auth.id, &sources, dst_dir.to_str().unwrap(), false).unwrap();
        let elapsed_us = t0.elapsed().as_micros();

        assert_eq!(res.processed.len(), count);
        for i in 0..count {
            assert_eq!(
                std::fs::read_to_string(work.join(format!("c_{i}.txt"))).unwrap(),
                format!("copy-{i}")
            );
            assert_eq!(
                std::fs::read_to_string(dst_dir.join(format!("c_{i}.txt"))).unwrap(),
                format!("copy-{i}")
            );
        }
        println!(
            "AFTER batch_copy_{count}: total={}us ({:.2}ms) | originals_intact=true",
            elapsed_us,
            elapsed_us as f64 / 1000.0
        );
    }

    // 5. Create destination folder and move files into it in ONE single operation
    {
        let (_dir, _db, guardian, files, work) = setup_env();
        let dst_dir = work.join("nueva_carpeta").join("sub");
        let mut sources = Vec::new();
        for i in 0..3 {
            let p = work.join(format!("nm_{i}.txt"));
            std::fs::write(&p, format!("nm-{i}")).unwrap();
            sources.push(p.to_string_lossy().into_owned());
        }

        let t0 = Instant::now();
        let auth = files.request_batch_move(&sources, dst_dir.to_str().unwrap(), true).unwrap();
        guardian.approve_authorization_with_scope(&auth.id, &auth.operation_hash, true).unwrap();
        let res = files.execute_batch_move(&auth.id, &sources, dst_dir.to_str().unwrap(), true).unwrap();
        let elapsed_us = t0.elapsed().as_micros();

        assert!(dst_dir.is_dir());
        assert!(res.created_destination_dir.is_some());
        for i in 0..3 {
            assert!(!work.join(format!("nm_{i}.txt")).exists());
            assert_eq!(
                std::fs::read_to_string(dst_dir.join(format!("nm_{i}.txt"))).unwrap(),
                format!("nm-{i}")
            );
        }
        println!(
            "AFTER mkdir_plus_move_3: total={}us ({:.2}ms) | created_dir=true | auth_modals=1",
            elapsed_us,
            elapsed_us as f64 / 1000.0
        );
    }
}

#[test]
fn test_security_invariants_and_scoped_grant_reuse() {
    let (_dir, _db, guardian, files, work) = setup_env();
    let dst_dir = work.join("dest");
    std::fs::create_dir_all(&dst_dir).unwrap();

    let good = work.join("ok.txt");
    std::fs::write(&good, "ok").unwrap();

    // Mixed batch with traversal / outside path must be REJECTED atomically before touching disk
    let bad_traversal = format!("{}/../escape.txt", work.display());
    assert!(files
        .request_batch_move(
            &[good.to_string_lossy().into_owned(), bad_traversal],
            dst_dir.to_str().unwrap(),
            false
        )
        .is_err());
    assert!(good.exists());

    assert!(files
        .request_batch_move(
            &[good.to_string_lossy().into_owned(), "/etc/passwd".into()],
            dst_dir.to_str().unwrap(),
            false
        )
        .is_err());
    assert!(good.exists());

    // Scoped grant reuse works for files.move but is ALWAYS rejected for files.delete
    let auth = files
        .request_batch_move(&[good.to_string_lossy().into_owned()], dst_dir.to_str().unwrap(), false)
        .unwrap();
    assert!(auth.allow_session_remember);
    let fids = auth.folder_ids.clone();
    guardian
        .approve_authorization_with_scope(&auth.id, &auth.operation_hash, true)
        .unwrap();
    assert!(guardian.has_folder_scope("files.move", &fids));
    files
        .execute_batch_move(&auth.id, &[good.to_string_lossy().into_owned()], dst_dir.to_str().unwrap(), false)
        .unwrap();

    // Destructive delete MUST NEVER allow remember or scope grant
    let moved_path = dst_dir.join("ok.txt");
    let del_auth = files.request_delete_file(moved_path.to_str().unwrap()).unwrap();
    assert!(del_auth.requires_enhanced_confirm);
    assert!(!del_auth.allow_session_remember);
    assert!(guardian.grant_folder_scope("files.delete", &fids[0], 900).is_err());
    assert!(!guardian.has_folder_scope("files.delete", &fids));

    // Revoking folder clears scoped grant immediately
    guardian.revoke_folder_scopes(&fids[0]);
    assert!(!guardian.has_folder_scope("files.move", &fids));
}

#[tokio::test]
async fn test_end_to_end_pipeline_think_false_cache_coalescing_and_telemetry() {
    let dir = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open(&dir.path().join("e2e.sqlite")).unwrap());
    let guardian = Arc::new(GuardianEngine::new(db.clone(), dir.path()).unwrap());
    let files = Arc::new(FilesService::new(db.clone(), guardian.clone()));
    let registry = Arc::new(ProviderRegistry::new(db.clone()));
    let chat = ChatService::new(db.clone(), registry, guardian.clone(), files.clone());

    let work = dir.path().join("workspace");
    std::fs::create_dir_all(&work).unwrap();
    let folder = files.authorize_folder(work.to_str().unwrap(), "Workspace", false).unwrap();

    // Pre-grant folder scope for `files.move` (simulating previously granted permission)
    guardian.grant_folder_scope("files.move", &folder.id, 900).unwrap();

    let mut srcs = Vec::new();
    for i in 0..3 {
        let p = work.join(format!("doc_{i}.txt"));
        std::fs::write(&p, format!("contenido-{i}")).unwrap();
        srcs.push(p);
    }
    let dest = work.join("organizado");

    let show_hits = Arc::new(AtomicUsize::new(0));
    let chat_hits = Arc::new(AtomicUsize::new(0));
    let captured_bodies: Arc<Mutex<Vec<serde_json::Value>>> = Arc::new(Mutex::new(Vec::new()));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    db.update_provider_url("ollama-local", &format!("http://{addr}")).unwrap();

    let show_hits_srv = show_hits.clone();
    let chat_hits_srv = chat_hits.clone();
    let bodies_srv = captured_bodies.clone();
    let s0 = srcs[0].to_string_lossy().into_owned();
    let s1 = srcs[1].to_string_lossy().into_owned();
    let s2 = srcs[2].to_string_lossy().into_owned();
    let dest_str = dest.to_string_lossy().into_owned();

    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else { break };
            let mut buf = vec![0u8; 65536];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            if n == 0 {
                continue;
            }
            let raw = String::from_utf8_lossy(&buf[..n]).into_owned();
            let header_end = raw.find("\r\n\r\n").unwrap_or(raw.len());
            let first_line = raw.lines().next().unwrap_or("");
            let body_str = if header_end + 4 <= raw.len() { &raw[header_end + 4..] } else { "" };

            let resp_body = if first_line.starts_with("POST /api/show") {
                show_hits_srv.fetch_add(1, Ordering::SeqCst);
                r#"{"capabilities":["completion","tools","thinking"],"model_info":{"qwen3.context_length":40960}}"#.to_string()
            } else if first_line.starts_with("POST /api/chat") {
                let hit = chat_hits_srv.fetch_add(1, Ordering::SeqCst);
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(body_str) {
                    bodies_srv.lock().unwrap().push(parsed);
                }
                if hit == 0 {
                    // Simulate qwen3:8b emitting create_directory + 3 individual move_file calls in ONE turn
                    let tc_json = serde_json::json!({
                        "message": {
                            "role": "assistant",
                            "content": "Organizando tus 3 archivos ahora.",
                            "tool_calls": [
                                { "function": { "name": "create_directory", "arguments": { "path": dest_str } } },
                                { "function": { "name": "move_file", "arguments": { "source_path": s0, "destination_path": format!("{}/doc_0.txt", dest_str) } } },
                                { "function": { "name": "move_file", "arguments": { "source_path": s1, "destination_path": format!("{}/doc_1.txt", dest_str) } } },
                                { "function": { "name": "move_file", "arguments": { "source_path": s2, "destination_path": format!("{}/doc_2.txt", dest_str) } } }
                            ]
                        },
                        "done": true,
                        "eval_count": 64,
                        "total_duration": 150000000u64
                    });
                    format!("{tc_json}\n")
                } else {
                    // Second turn: repeat with `move_files` already authorized via scoped grant
                    let tc_json = serde_json::json!({
                        "message": {
                            "role": "assistant",
                            "content": "Listo.",
                            "tool_calls": [
                                {
                                    "function": {
                                        "name": "move_files",
                                        "arguments": {
                                            "sources": [format!("{}/doc_0.txt", dest_str)],
                                            "destination_dir": dest_str,
                                            "create_destination_dir": false
                                        }
                                    }
                                }
                            ]
                        },
                        "done": true,
                        "eval_count": 24,
                        "total_duration": 50000000u64
                    });
                    format!("{tc_json}\n")
                }
            } else {
                "{}".to_string()
            };

            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                resp_body.len(),
                resp_body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let conv = chat
        .create_conversation(Some("Perf".into()), "ollama-local".into(), "qwen3:8b".into(), None)
        .unwrap();

    // Turn 1: create_directory + 3 move_file coalesced into 1 batch_move, executed immediately with 1 LLM call!
    let (msg1, trace1) = chat
        .execute_chat_turn_headless(
            conv.id.clone(),
            "Crea la carpeta organizado y mueve los 3 archivos ahí".into(),
            "ollama-local".into(),
            "qwen3:8b".into(),
            false,
        )
        .await
        .unwrap();

    // Turn 2: verifies `/api/show` cache is reused (still only 1 HTTP hit total!)
    let (_msg2, trace2) = chat
        .execute_chat_turn_headless(
            conv.id.clone(),
            "Mueve doc_0 dentro de organizado".into(),
            "ollama-local".into(),
            "qwen3:8b".into(),
            false,
        )
        .await
        .unwrap();

    // Files really moved on disk!
    assert!(dest.is_dir());
    for i in 0..3 {
        assert!(!srcs[i].exists());
        assert_eq!(
            std::fs::read_to_string(dest.join(format!("doc_{i}.txt"))).unwrap(),
            format!("contenido-{i}")
        );
    }

    // Verify optimization invariants:
    assert_eq!(show_hits.load(Ordering::SeqCst), 1, "/api/show must be cached across turns");
    assert_eq!(trace1.llm_calls, 1, "short-circuit must eliminate redundant final LLM round");
    assert!(trace1.batched, "mkdir + 3 move_file must coalesce into single batch_move");
    assert!(trace1.scope_grant_reused, "scoped grant must be reused without modal");
    assert!(trace1.think_suppressed, "qwen3:8b must send think: false");
    assert!(trace1.short_circuited_final_llm);
    assert!(trace1.kv_cache_preserved);
    assert_eq!(trace1.files_processed, 3);

    // Check actual HTTP body sent to Ollama
    let bodies = captured_bodies.lock().unwrap();
    assert_eq!(bodies[0]["think"], false);
    assert_eq!(bodies[0]["keep_alive"], "10m");
    assert!(bodies[0]["tools"].as_array().unwrap().len() == build_poma_tools().len());

    // Telemetry persisted in SQLite audit_log and NOT leaked into chat text!
    let telem = db.list_telemetry_logs(10).unwrap();
    assert_eq!(telem.len(), 2);
    assert!(!msg1.content.contains("model_tool_call_ms"));
    assert!(!msg1.content.contains("kv_cache_preserved"));

    let tools_json = serde_json::to_string(&build_poma_tools()).unwrap();
    println!(
        "AFTER prompt_chars={} | tools_json_chars={} | show_hits={} | turn1_total_ms={} | turn1_llm_calls={} | turn1_auth_ms={} | turn1_exec_ms={} | turn2_cap_check_ms={}",
        trace1.system_prompt_chars,
        tools_json.len(),
        show_hits.load(Ordering::SeqCst),
        trace1.total_ms,
        trace1.llm_calls,
        trace1.authorization_ms,
        trace1.execution_ms,
        trace2.capability_check_ms
    );
    println!("AFTER DEFAULT_SYSTEM_PROMPT chars={}", DEFAULT_SYSTEM_PROMPT.len());
}
