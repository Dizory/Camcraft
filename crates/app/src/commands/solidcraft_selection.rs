//! Prepare one undo step for an explicit SolidCraft import selection (#10107).
//! Provenance: CamCraft's existing model, fixture and stock commands.

use std::collections::HashSet;

use camcraft_geometry::solidcraft::Snapshot;
use flecs_ecs::prelude::World;

use super::{
    BatchCommand, Command, CommandError, ImportFixture, ImportModel, SetStock, SetStockSourceOnly,
};
use crate::{setup, setup_stock};

/// The role the user assigns to an imported body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Model,
    Fixture,
    Stock,
}

/// Check a proposed fresh name without changing the document.
pub fn check_name(world: &World, name: &str) -> Result<(), CommandError> {
    if name.len() > 256 || name.chars().any(char::is_control) {
        return Err(CommandError::Invalid(
            "model names must be free of control characters and at most 256 bytes".into(),
        ));
    }
    if name == crate::fixture::MACHINE_TABLE {
        return Err(CommandError::Invalid(format!(
            "'{name}' names the derived machine table"
        )));
    }
    super::duplicate_model::checked_name(world, name).map(|_| ())
}

/// Prepare the checked snapshots and their chosen roles in `setup` in one
/// batch. The caller runs the returned command only after every row is ready.
pub fn prepare(
    world: &World,
    setup: Option<&str>,
    rows: Vec<(String, Role, Snapshot)>,
) -> Result<BatchCommand, CommandError> {
    if rows.is_empty() {
        return Err(CommandError::Invalid("select at least one body".into()));
    }
    if let Some(name) = setup
        && !setup::exists(world, name)
    {
        return Err(CommandError::NotFound(name.into()));
    }
    let stocks = rows
        .iter()
        .filter(|(_, role, _)| *role == Role::Stock)
        .count();
    if stocks > 1 {
        return Err(CommandError::Invalid(
            "choose at most one stock body for the setup".into(),
        ));
    }
    if stocks == 1
        && let Some(name) = setup
        && setup_stock::effective(world, name) == Some(setup_stock::StockSource::FromPrevious)
    {
        return Err(CommandError::Invalid(format!(
            "'{name}' takes stock from the previous setup. Set it to use its own stock before importing a blank."
        )));
    }
    let mut names = HashSet::new();
    for (name, _, body) in &rows {
        check_name(world, name)?;
        if !names.insert(name) {
            return Err(CommandError::NameConflict(name.clone()));
        }
        if body.mesh.is_empty() || !body.mesh.all_finite() {
            return Err(CommandError::Invalid(format!(
                "'{name}' has no usable geometry"
            )));
        }
    }
    let mut commands: Vec<Box<dyn Command>> = Vec::new();
    for (name, role, body) in rows {
        let import = ImportModel::from_mesh(&name, body.mesh).with_source_faces(body.faces);
        match role {
            Role::Model => commands.push(Box::new(import)),
            Role::Fixture => commands.push(Box::new(ImportFixture::new(world, import, setup)?)),
            Role::Stock => {
                let facets = &import.mesh().facets;
                let stock =
                    SetStock::for_planned_model(world, setup, name.clone(), facets.clone())?;
                let mark = SetStockSourceOnly::for_planned_model(
                    setup::stock_entity_name(world, setup),
                    name,
                    facets,
                );
                commands.push(Box::new(import));
                commands.push(Box::new(stock));
                commands.push(Box::new(mark));
            }
        }
    }
    Ok(BatchCommand::new("Import SolidCraft bodies", commands))
}
