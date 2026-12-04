use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    database
        .add_connection(
            "mysql",
            ConnectionConfig::new("mysql://janjiyan_rust@127.0.0.1/janjiyan_rust")
                .initialize("SET time_zone = '+00:00'"),
        )
        .apply_env(env);

    database
}
