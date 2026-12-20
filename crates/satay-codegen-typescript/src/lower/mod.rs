//! Semantic IR validation and lowering to the TypeScript codegen model.

mod constraint;
mod operation;
mod schema;

use crate::error::Error;
use crate::model::Api;

/// Lowers a finalized [`satay_ir::Api`] into the TypeScript render model.
pub(crate) fn lower_model(api: &satay_ir::Api) -> Result<Api, Error> {
    if let Some(diagnostic) = &api.http().diagnostic {
        return Err(Error::Frontend(diagnostic.clone()));
    }

    let mut schema_lowerer = schema::SchemaLowerer::new(api);
    let components = schema_lowerer.lower_components()?;

    let server_url = api.http().servers.first().map(|server| server.url.clone());
    let security_schemes = operation::lower_security_schemes(&api.http().security_schemes);
    let (operations, mut used_type_names) =
        operation::lower_operations(api, &components, &security_schemes, &mut schema_lowerer)?;
    let groups = operation::lower_groups(
        &api.http().tags,
        &security_schemes,
        &operations,
        &mut used_type_names,
    );

    Ok(Api {
        server_url,
        security_schemes,
        components,
        groups,
        operations,
    })
}
