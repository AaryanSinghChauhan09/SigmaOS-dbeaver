#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DBeaverError {
    #[error("connection name cannot be empty")]
    EmptyName,
    #[error("duplicate connection '{0}'")]
    DuplicateConnection(String),
    #[error("connection '{0}' not found")]
    NotFound(String),
    #[error("unsupported driver type '{0}'")]
    UnsupportedDriver(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DbDriver {
    PostgreSQL,
    MySQL,
    SQLite,
    MongoDB,
    Redis,
}

impl std::str::FromStr for DbDriver {
    type Err = DBeaverError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "postgresql" | "postgres" => Ok(Self::PostgreSQL),
            "mysql" => Ok(Self::MySQL),
            "sqlite" => Ok(Self::SQLite),
            "mongodb" | "mongo" => Ok(Self::MongoDB),
            "redis" => Ok(Self::Redis),
            other => Err(DBeaverError::UnsupportedDriver(other.to_string())),
        }
    }
}

impl DbDriver {
    pub fn default_port(self) -> u16 {
        match self {
            Self::PostgreSQL => 5432,
            Self::MySQL => 3306,
            Self::SQLite => 0,
            Self::MongoDB => 27017,
            Self::Redis => 6379,
        }
    }
}

/// A DBeaver database connection configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DBeaverConnection {
    pub name: String,
    pub driver: DbDriver,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub username: String,
    pub read_only: bool,
    pub properties: BTreeMap<String, String>,
}

impl DBeaverConnection {
    pub fn new(
        name: impl Into<String>,
        driver: DbDriver,
        host: impl Into<String>,
        database: impl Into<String>,
        username: impl Into<String>,
    ) -> Result<Self, DBeaverError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(DBeaverError::EmptyName);
        }
        Ok(Self {
            name,
            port: driver.default_port(),
            driver,
            host: host.into(),
            database: database.into(),
            username: username.into(),
            read_only: false,
            properties: BTreeMap::new(),
        })
    }
}

/// DBeaver workspace connection registry.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct DBeaverWorkspace {
    connections: BTreeMap<String, DBeaverConnection>,
}

impl DBeaverWorkspace {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_connection(&mut self, conn: DBeaverConnection) -> Result<(), DBeaverError> {
        if self.connections.contains_key(&conn.name) {
            return Err(DBeaverError::DuplicateConnection(conn.name));
        }
        self.connections.insert(conn.name.clone(), conn);
        Ok(())
    }

    pub fn get_connection(&self, name: &str) -> Result<&DBeaverConnection, DBeaverError> {
        self.connections
            .get(name)
            .ok_or_else(|| DBeaverError::NotFound(name.to_string()))
    }

    pub fn connections_by_driver(&self, driver: DbDriver) -> Vec<&DBeaverConnection> {
        self.connections
            .values()
            .filter(|c| c.driver == driver)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn test_add_and_lookup_connection_aaa() {
        // Arrange
        let mut ws = DBeaverWorkspace::new();
        let conn = DBeaverConnection::new(
            "analytics-pg",
            DbDriver::PostgreSQL,
            "db.local",
            "analytics",
            "admin",
        )
        .unwrap();
        ws.add_connection(conn).unwrap();

        // Act
        let retrieved = ws.get_connection("analytics-pg").unwrap();

        // Assert
        assert_eq!(retrieved.driver, DbDriver::PostgreSQL);
        assert_eq!(retrieved.port, 5432);
    }

    #[test]
    fn test_duplicate_connection_rejected_aaa() {
        // Arrange
        let mut ws = DBeaverWorkspace::new();
        ws.add_connection(
            DBeaverConnection::new("mydb", DbDriver::MySQL, "mysql.local", "app", "root").unwrap(),
        )
        .unwrap();

        // Act
        let result = ws.add_connection(
            DBeaverConnection::new("mydb", DbDriver::MySQL, "mysql.local", "app2", "root").unwrap(),
        );

        // Assert
        assert_eq!(
            result,
            Err(DBeaverError::DuplicateConnection("mydb".to_string()))
        );
    }

    #[test]
    fn test_filter_by_driver_aaa() {
        // Arrange
        let mut ws = DBeaverWorkspace::new();
        ws.add_connection(
            DBeaverConnection::new("pg1", DbDriver::PostgreSQL, "pg.local", "db1", "u").unwrap(),
        )
        .unwrap();
        ws.add_connection(
            DBeaverConnection::new("mongo1", DbDriver::MongoDB, "mongo.local", "db2", "u").unwrap(),
        )
        .unwrap();

        // Act
        let pg_conns = ws.connections_by_driver(DbDriver::PostgreSQL);

        // Assert
        assert_eq!(pg_conns.len(), 1);
        assert_eq!(pg_conns[0].name, "pg1");
    }

    #[test]
    fn test_empty_connection_name_rejected() {
        // Arrange / Act
        let result = DBeaverConnection::new("  ", DbDriver::PostgreSQL, "host", "db", "user");

        // Assert
        assert_eq!(result, Err(DBeaverError::EmptyName));
    }

    #[test]
    fn test_connection_not_found() {
        // Arrange
        let ws = DBeaverWorkspace::new();

        // Act
        let result = ws.get_connection("nonexistent");

        // Assert
        assert_eq!(
            result,
            Err(DBeaverError::NotFound("nonexistent".to_string()))
        );
    }

    #[test]
    fn test_unsupported_driver() {
        // Arrange / Act
        let result = DbDriver::from_str("oracle");

        // Assert
        assert_eq!(
            result,
            Err(DBeaverError::UnsupportedDriver("oracle".to_string()))
        );
    }

    #[test]
    fn test_driver_default_ports() {
        // Arrange / Act / Assert
        assert_eq!(DbDriver::PostgreSQL.default_port(), 5432);
        assert_eq!(DbDriver::MySQL.default_port(), 3306);
        assert_eq!(DbDriver::SQLite.default_port(), 0);
        assert_eq!(DbDriver::MongoDB.default_port(), 27017);
        assert_eq!(DbDriver::Redis.default_port(), 6379);
    }

    #[test]
    fn test_driver_from_str_aliases() {
        // Arrange / Act / Assert
        assert_eq!(DbDriver::from_str("postgres"), Ok(DbDriver::PostgreSQL));
        assert_eq!(DbDriver::from_str("postgresql"), Ok(DbDriver::PostgreSQL));
        assert_eq!(DbDriver::from_str("mysql"), Ok(DbDriver::MySQL));
        assert_eq!(DbDriver::from_str("mongo"), Ok(DbDriver::MongoDB));
    }

    #[test]
    fn test_connection_properties() {
        // Arrange
        let mut conn =
            DBeaverConnection::new("test", DbDriver::PostgreSQL, "host", "db", "user").unwrap();
        conn.properties
            .insert("ssl".to_string(), "true".to_string());
        conn.read_only = true;

        // Assert
        assert_eq!(conn.properties.get("ssl"), Some(&"true".to_string()));
        assert!(conn.read_only);
    }

    #[test]
    fn test_multiple_drivers_filtering() {
        // Arrange
        let mut ws = DBeaverWorkspace::new();
        ws.add_connection(
            DBeaverConnection::new("pg1", DbDriver::PostgreSQL, "pg1.local", "db1", "u").unwrap(),
        )
        .unwrap();
        ws.add_connection(
            DBeaverConnection::new("pg2", DbDriver::PostgreSQL, "pg2.local", "db2", "u").unwrap(),
        )
        .unwrap();
        ws.add_connection(
            DBeaverConnection::new("my1", DbDriver::MySQL, "mysql.local", "db3", "u").unwrap(),
        )
        .unwrap();
        ws.add_connection(
            DBeaverConnection::new("sqlite1", DbDriver::SQLite, "file.db", "db4", "u").unwrap(),
        )
        .unwrap();

        // Act
        let pg_conns = ws.connections_by_driver(DbDriver::PostgreSQL);
        let mysql_conns = ws.connections_by_driver(DbDriver::MySQL);

        // Assert
        assert_eq!(pg_conns.len(), 2);
        assert_eq!(mysql_conns.len(), 1);
    }
}
