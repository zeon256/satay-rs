//! Round-trips JSON through the generated client and models crates.

use satay_split_fixture_client::operations::update_pet::{
    decode_update_pet_response, encode_update_pet,
};
use satay_split_fixture_client::runtime::{ResponseParts, StatusCode, http};
use satay_split_fixture_client::{
    Api, Pet, PetStatus, PetTag, UpdatePetInput, UpdatePetResponse, types,
};

fn decode(body: &[u8]) -> Pet {
    let response = ResponseParts {
        status: StatusCode::OK,
        headers: http::HeaderMap::new(),
        body: body.to_vec(),
    };
    let UpdatePetResponse::Ok(pet) =
        decode_update_pet_response(response.as_bytes()).expect("decode pet")
    else {
        panic!("expected a pet");
    };
    pet
}

#[test]
fn json_round_trips_through_client() {
    let pet = decode(
        br#"{"id":"p1","name":"Rex","status":"adopted","tag":"good-dog","lastCheckup":{"clinic":"Vet","weightKg":"12.5"},"attributes":{"collar":{"color":"red"}}}"#,
    );
    assert_eq!(pet.status, PetStatus::Adopted);
    assert_eq!(
        pet.tag.clone().map(PetTag::into_inner).as_deref(),
        Some("good-dog")
    );
    assert_eq!(
        pet.last_checkup
            .as_ref()
            .and_then(|checkup| checkup.weight_kg),
        Some(12.5)
    );
    assert_eq!(
        pet.attributes
            .as_ref()
            .and_then(|attributes| attributes.get("collar"))
            .map(ToString::to_string)
            .as_deref(),
        Some(r#"{"color":"red"}"#)
    );

    let request = encode_update_pet(UpdatePetInput::new("p1", pet.clone())).expect("encode pet");
    assert_eq!(request.method(), http::Method::PUT);
    assert_eq!(request.uri(), "/pets/p1");
    assert_eq!(decode(request.body()), pet);
}

#[test]
fn invalid_nested_value_decodes_as_none() {
    let pet = decode(
        br#"{"id":"p1","name":"Rex","status":"available","lastCheckup":{"weightKg":"heavy"}}"#,
    );
    assert_eq!(pet.last_checkup, None);
}

#[test]
fn models_validate_patterns() {
    assert!(PetTag::try_new("Not A Tag".to_owned()).is_err());
}

#[test]
fn api_builder_and_reexported_models_share_identity() {
    let pet: satay_split_fixture_models::Pet =
        decode(br#"{"id":"p2","name":"Luna","status":"available"}"#);
    let via_types: types::Pet = pet;
    let via_client: Pet = via_types;

    let request = Api::new()
        .pets()
        .update_pet("p2", via_client.clone())
        .request()
        .expect("build request via Api");
    assert_eq!(request.method(), http::Method::PUT);
    assert_eq!(request.uri(), "https://pets.example.com/v1/pets/p2");
    assert_eq!(decode(request.body()), via_client);
}
