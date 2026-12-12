use odmo_application::{account::AccountRepository, character::CharacterRepository};
use odmo_persistence::pg::PgRepository;
use odmo_types::{DEFAULT_PARTNER_MODEL_ID, DEFAULT_TAMER_MODEL_ID};
use sqlx::postgres::PgConnectOptions;

// Run against a freshly created, disposable PostgreSQL database.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires a disposable loopback PostgreSQL database named odmo_test_shared"]
async fn separate_repositories_share_character_changes() -> anyhow::Result<()> {
    let url = std::env::var("ODMO_TEST_DATABASE_URL")?;
    let options: PgConnectOptions = url
        .parse()
        .map_err(|_| anyhow::anyhow!("invalid ODMO_TEST_DATABASE_URL"))?;
    anyhow::ensure!(
        options.get_host() == "127.0.0.1" && options.get_database() == Some("odmo_test_shared"),
        "the test requires a disposable database named odmo_test_shared on loopback"
    );

    let account_repo = PgRepository::open(&url).await?;
    account_repo.migrate().await?;
    let character_repo = PgRepository::open(&url).await?;
    let game_repo = PgRepository::open(&url).await?;

    let account_id: i64 = sqlx::query_scalar(
        "INSERT INTO accounts (username, password_hash, email) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind("shared_fixture")
    .bind("unusable-test-fixture")
    .bind("shared_fixture@example.invalid")
    .fetch_one(account_repo.pool())
    .await?;
    let account_id = u64::try_from(account_id)?;
    assert_eq!(
        account_repo
            .account_by_username("shared_fixture")
            .await?
            .expect("account should be visible")
            .id,
        account_id
    );

    let created = character_repo.create_character(
        account_id,
        0,
        "SharedFixture".to_owned(),
        DEFAULT_TAMER_MODEL_ID,
        "TestPartner".to_owned(),
        DEFAULT_PARTNER_MODEL_ID,
    ).await?;
    assert_eq!(
        game_repo
            .character_by_id(created.id)
            .await?
            .expect("game repository should see the new character")
            .name,
        created.name
    );

    game_repo.update_character_position(created.id, 12_345, 23_456, 0.0).await?;
    let characters = character_repo.list_characters_by_account(account_id).await?;
    assert_eq!(characters.len(), 1);
    assert_eq!(characters[0].id, created.id);
    assert_eq!((characters[0].x, characters[0].y), (12_345, 23_456));
    Ok(())
}
