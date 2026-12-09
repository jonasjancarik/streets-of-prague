//! Focused CPU carrier for actual Source sight readiness.
#[path = "../src/native_police_support.rs"]
mod native_police_support;
#[allow(dead_code)]
#[path = "../src/native_police_assets.rs"]
mod native_police_assets;
#[path = "../src/native_police_main/immutable_roles.rs"]
mod immutable_roles;

#[test]
fn actual_police_roles_skip_only_current_proofs_and_preserve_preparation_outcomes() {
    use sop_world::models::{ModelIdentity, avatar::PreparedAvatar};
    let data = std::path::PathBuf::from(std::env::var_os("SOP_ASSETS").expect("actual root public assets"));
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let assets = runtime.block_on(native_police_assets::Assets::prepare_with_read(&async |path: &str, remaining: usize| {
        let value = std::fs::read(data.join(path))?;
        anyhow::ensure!(value.capacity() <= remaining, "actual Police encoded remaining capacity");
        Ok(value)
    })).unwrap();
    let roles = assets.roles();
    assert_eq!(roles.map(|r| r.source.choice.index()), [10, 2]);
    // The Native caller supplies police_cars::MAX_INSTANCES (1024) to the
    // unchanged renderer getter. This CPU carrier does not link a GPU bank.
    let capacity = 1024;
    let proofs: [(ModelIdentity, usize); 2] = roles.map(|r| (r.source.identity(), capacity));
    // This exercises the production policy with real Source identities, not a
    // fabricated ReadyCityAvatars. Renderer/device/Scene validation is unchanged
    // and still needs the actual runtime/recovery qualification.
    let current = |roles: [&PreparedAvatar; 2], capacity| roles.map(|role| {
        proofs.iter().any(|(owner, room)| role.source.owns(owner) && *room == capacity)
    });
    let mut called = Vec::new();
    assert!(runtime.block_on(immutable_roles::prepare(roles, [false; 2], async |role| {
        called.push(role.source.choice.index()); Ok(true)
    })).unwrap());
    assert_eq!(called, [10, 2], "cold source order");
    called.clear();
    assert!(runtime.block_on(immutable_roles::prepare(roles, current(roles, capacity), async |role| {
        called.push(role.source.choice.index()); Ok(true)
    })).unwrap());
    assert!(called.is_empty(), "installed exact current roles need no cold preparation");
    assert!(runtime.block_on(immutable_roles::prepare(roles, current(roles, capacity - 1), async |role| {
        called.push(role.source.choice.index()); Ok(true)
    })).unwrap());
    assert_eq!(called, [10, 2], "a capacity mismatch cannot certify either role");
    called.clear();
    let replacement = PreparedAvatar::prepare_police_member(1,
        &std::fs::read(data.join("rocketbox/female-adult-05.glb")).unwrap(),
        &std::fs::read(data.join("rocketbox/police-female-adult-05.ktx2")).unwrap(),
        &std::fs::read(data.join("rocketbox/clips.bin")).unwrap(),
        &std::fs::read(data.join("rocketbox/actions.bin")).unwrap()).unwrap();
    let replaced = [roles[0], &replacement];
    assert_eq!(current(replaced, capacity), [true, false]);
    assert!(runtime.block_on(immutable_roles::prepare(replaced, current(replaced, capacity), async |role| {
        called.push(role.source.choice.index()); Ok(true)
    })).unwrap());
    assert_eq!(called, [2], "same input bytes in a new Source lifetime need preparation");
    called.clear();
    assert!(!runtime.block_on(immutable_roles::prepare(roles, [true, false], async |role| {
        called.push(role.source.choice.index()); Ok(false)
    })).unwrap());
    assert_eq!(called, [2], "partial second-role funding refusal remains a hold");
    called.clear();
    assert!(!runtime.block_on(immutable_roles::prepare(roles, [false; 2], async |role| {
        called.push(role.source.choice.index()); Ok(false)
    })).unwrap());
    assert_eq!(called, [10], "first refusal cannot advance the second role");
    called.clear();
    let failure = runtime.block_on(immutable_roles::prepare(roles, [true, false], async |role| {
        called.push(role.source.choice.index()); anyhow::bail!("actual preparation failure retained")
    })).unwrap_err();
    assert_eq!(failure.to_string(), "actual preparation failure retained");
    assert_eq!(called, [2], "a genuine current preparation Err is not readiness");
    called.clear();
    // A renderer/Scene proof revoked by recovery is false again; the policy
    // retries both actual Sources without retaining any local current bit.
    assert!(runtime.block_on(immutable_roles::prepare(roles, [false; 2], async |role| {
        called.push(role.source.choice.index()); Ok(true)
    })).unwrap());
    assert_eq!(called, [10, 2]);
    println!("actual Native Police Sources: cold[10,2], ready[], new identity[2], wrong capacity[10,2], partial/refused/error order preserved; CPU policy only, no GPU recovery claim");
}
