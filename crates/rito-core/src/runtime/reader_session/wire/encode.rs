mod artifact;
mod publication;

use super::{
    primitives::Writer, READER_ADJACENT_REQUEST_WIRE_MAGIC, READER_ARTIFACT_WIRE_MAGIC,
    READER_BACKGROUND_ADVANCE_WIRE_MAGIC, READER_BACKGROUND_HANDOFF_ACK_WIRE_MAGIC,
    READER_BACKGROUND_HANDOFF_WIRE_MAGIC, READER_BACKGROUND_REQUEST_WIRE_MAGIC,
    READER_EXACT_SOURCE_RANGE_REQUEST_WIRE_MAGIC, READER_EXACT_SOURCE_RANGE_RESOLUTION_WIRE_MAGIC,
    READER_FOREGROUND_HANDOFF_ACK_WIRE_MAGIC, READER_FOREGROUND_HANDOFF_WIRE_MAGIC,
    READER_PUBLICATION_WIRE_MAGIC, READER_REQUEST_WIRE_MAGIC, READER_RESOURCE_WIRE_MAGIC,
    READER_WIRE_VERSION,
};
use crate::runtime::reader_session::{
    reader_resource_bytes_max, ReaderAdjacentDirection, ReaderAdjacentRequest, ReaderArtifact,
    ReaderArtifactRequest, ReaderBackgroundAdvance, ReaderBackgroundHandoff,
    ReaderBackgroundHandoffAck, ReaderBackgroundRequest, ReaderBackgroundState, ReaderError,
    ReaderExactSourceRangeRequest, ReaderExactSourceRangeResolution, ReaderExactSourceRangeStatus,
    ReaderFootnote, ReaderFootnoteKind, ReaderForegroundHandoff, ReaderForegroundHandoffAck,
    ReaderLayout, ReaderLocator, ReaderPageRecords, ReaderPublication, ReaderResource,
    ReaderSearchRequest, ReaderSearchResponse, ReaderSourcePoint, ReaderSourceRange,
    ReaderSpreadMode, ReaderSpreadRequest, ReaderTextPosition, ReaderTextRangeGeometry,
    ReaderTextRangeRequest, ReaderTextRenderingProfile, READER_PROTOCOL_VERSION,
    READER_PUBLICATION_WIRE_BYTES_MAX,
};

pub(super) fn artifact(value: &ReaderArtifact) -> Result<Vec<u8>, ReaderError> {
    if value.protocol_version != READER_PROTOCOL_VERSION {
        return Err(super::primitives::invalid(format!(
            "unsupported artifact protocol version: {}",
            value.protocol_version
        )));
    }
    let mut writer = Writer::message(READER_ARTIFACT_WIRE_MAGIC, READER_WIRE_VERSION);
    artifact::body(&mut writer, value)?;
    writer.finish_message()
}

pub(super) fn request(value: &ReaderArtifactRequest) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.session_id, "sessionId")?;
    super::primitives::external_id(value.request_id, "requestId")?;
    let mut writer = Writer::message(READER_REQUEST_WIRE_MAGIC, READER_WIRE_VERSION);
    writer.u64(value.session_id);
    writer.u64(value.request_id);
    layout(&mut writer, &value.layout)?;
    locator(&mut writer, &value.locator)?;
    writer.u32(text_profile(value.text_profile));
    writer.finish_message()
}

pub(super) fn adjacent_request(value: &ReaderAdjacentRequest) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.session_id, "sessionId")?;
    super::primitives::external_id(value.request_id, "requestId")?;
    super::primitives::external_id(value.from_artifact_id, "fromArtifactId")?;
    let mut writer = Writer::message(READER_ADJACENT_REQUEST_WIRE_MAGIC, READER_WIRE_VERSION);
    writer.u64(value.session_id);
    writer.u64(value.request_id);
    writer.u64(value.from_artifact_id);
    writer.u32(adjacent_direction(value.direction));
    writer.finish_message()
}

pub(super) fn spread_request(value: &ReaderSpreadRequest) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.session_id, "sessionId")?;
    super::primitives::external_id(value.request_id, "requestId")?;
    super::primitives::external_id(value.from_artifact_id, "fromArtifactId")?;
    let mut writer = Writer::message(super::READER_SPREAD_REQUEST_WIRE_MAGIC, READER_WIRE_VERSION);
    writer.u64(value.session_id);
    writer.u64(value.request_id);
    writer.u64(value.from_artifact_id);
    writer.u32(value.spread_index);
    writer.finish_message()
}

pub(super) fn foreground_handoff(value: &ReaderForegroundHandoff) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.session_id, "sessionId")?;
    validate_optional_external_id(
        value.expected_visible_artifact_id,
        "expectedVisibleArtifactId",
    )?;
    super::primitives::external_id(value.candidate_artifact_id, "candidateArtifactId")?;
    let mut writer = Writer::message(READER_FOREGROUND_HANDOFF_WIRE_MAGIC, READER_WIRE_VERSION);
    writer.u64(value.session_id);
    optional_external_id(&mut writer, value.expected_visible_artifact_id);
    writer.u64(value.candidate_artifact_id);
    writer.finish_message()
}

pub(super) fn foreground_handoff_ack(
    value: &ReaderForegroundHandoffAck,
) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.intent_request_id, "intentRequestId")?;
    validate_optional_external_id(value.replaced_artifact_id, "replacedArtifactId")?;
    super::primitives::external_id(value.visible_artifact_id, "visibleArtifactId")?;
    let mut writer = Writer::message(
        READER_FOREGROUND_HANDOFF_ACK_WIRE_MAGIC,
        READER_WIRE_VERSION,
    );
    writer.u64(value.intent_request_id);
    optional_external_id(&mut writer, value.replaced_artifact_id);
    writer.u64(value.visible_artifact_id);
    writer.finish_message()
}

pub(super) fn background_request(value: &ReaderBackgroundRequest) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.session_id, "sessionId")?;
    super::primitives::external_id(
        value.expected_visible_artifact_id,
        "expectedVisibleArtifactId",
    )?;
    let mut writer = Writer::message(READER_BACKGROUND_REQUEST_WIRE_MAGIC, READER_WIRE_VERSION);
    writer.u64(value.session_id);
    writer.u64(value.expected_visible_artifact_id);
    writer.u32(value.max_pages_per_quantum);
    writer.finish_message()
}

pub(super) fn background_advance(value: &ReaderBackgroundAdvance) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.intent_request_id, "intentRequestId")?;
    super::primitives::external_id(value.replaces_artifact_id, "replacesArtifactId")?;
    let artifact = value
        .artifact
        .as_ref()
        .map(super::encode_reader_artifact)
        .transpose()?;
    let mut writer = Writer::message(READER_BACKGROUND_ADVANCE_WIRE_MAGIC, READER_WIRE_VERSION);
    writer.u32(background_state(value.state));
    writer.u64(value.intent_request_id);
    writer.u64(value.replaces_artifact_id);
    writer.bool(value.moves_visible_content);
    writer.blob(
        artifact.as_deref().unwrap_or_default(),
        "background artifact",
    )?;
    writer.finish_message()
}

pub(super) fn background_handoff(value: &ReaderBackgroundHandoff) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.session_id, "sessionId")?;
    super::primitives::external_id(
        value.expected_visible_artifact_id,
        "expectedVisibleArtifactId",
    )?;
    super::primitives::external_id(value.candidate_artifact_id, "candidateArtifactId")?;
    let mut writer = Writer::message(READER_BACKGROUND_HANDOFF_WIRE_MAGIC, READER_WIRE_VERSION);
    writer.u64(value.session_id);
    writer.u64(value.expected_visible_artifact_id);
    writer.u64(value.candidate_artifact_id);
    writer.finish_message()
}

pub(super) fn background_handoff_ack(
    value: &ReaderBackgroundHandoffAck,
) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.intent_request_id, "intentRequestId")?;
    super::primitives::external_id(value.replaced_artifact_id, "replacedArtifactId")?;
    super::primitives::external_id(value.visible_artifact_id, "visibleArtifactId")?;
    let mut writer = Writer::message(
        READER_BACKGROUND_HANDOFF_ACK_WIRE_MAGIC,
        READER_WIRE_VERSION,
    );
    writer.u64(value.intent_request_id);
    writer.u64(value.replaced_artifact_id);
    writer.u64(value.visible_artifact_id);
    writer.finish_message()
}

pub(super) fn publication(value: &ReaderPublication) -> Result<Vec<u8>, ReaderError> {
    super::super::publication_info::validate_reader_publication(value)
        .map_err(super::primitives::invalid)?;
    super::primitives::external_id(value.session_id, "sessionId")?;
    let mut writer = Writer::message(READER_PUBLICATION_WIRE_MAGIC, READER_WIRE_VERSION);
    publication::body(&mut writer, value)?;
    let bytes = writer.finish_message()?;
    let byte_length = u64::try_from(bytes.len())
        .map_err(|_| super::primitives::overflow("publication wire byte length"))?;
    if byte_length > READER_PUBLICATION_WIRE_BYTES_MAX {
        return Err(super::primitives::overflow("publication wire byte limit"));
    }
    Ok(bytes)
}

pub(super) fn search_request(value: &ReaderSearchRequest) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.session_id, "sessionId")?;
    super::primitives::external_id(value.artifact_id, "artifactId")?;
    let mut writer = Writer::message(super::READER_SEARCH_REQUEST_WIRE_MAGIC, READER_WIRE_VERSION);
    writer.u64(value.session_id);
    writer.u64(value.artifact_id);
    writer.string(&value.query, "search query")?;
    writer.bool(value.case_sensitive);
    writer.bool(value.whole_word);
    writer.u32(value.limit);
    writer.finish_message()
}

pub(super) fn search_response(value: &ReaderSearchResponse) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.artifact_id, "artifactId")?;
    let mut writer = Writer::message(
        super::READER_SEARCH_RESPONSE_WIRE_MAGIC,
        READER_WIRE_VERSION,
    );
    writer.u64(value.artifact_id);
    writer.string(&value.query, "search query")?;
    writer.bool(value.truncated);
    writer.u32(value.searched_page_count);
    writer.count(value.results.len(), "search result count")?;
    for result in &value.results {
        writer.record(|writer| {
            writer.u32(result.page_index);
            writer.u32(result.spread_index);
            text_position(writer, result.start);
            text_position(writer, result.end);
            writer.string(&result.context, "search context")?;
            writer.option(result.locator.as_ref(), locator)
        })?;
    }
    writer.finish_message()
}

pub(super) fn text_range_request(value: &ReaderTextRangeRequest) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.session_id, "sessionId")?;
    super::primitives::external_id(value.artifact_id, "artifactId")?;
    let mut writer = Writer::message(
        super::READER_TEXT_RANGE_REQUEST_WIRE_MAGIC,
        READER_WIRE_VERSION,
    );
    writer.u64(value.session_id);
    writer.u64(value.artifact_id);
    writer.u32(value.page_index);
    text_position(&mut writer, value.start);
    text_position(&mut writer, value.end);
    writer.finish_message()
}

fn text_position(writer: &mut Writer, value: ReaderTextPosition) {
    writer.u32(value.block_index);
    writer.u32(value.line_index);
    writer.u32(value.run_index);
    writer.u32(value.char_index);
}

pub(super) fn text_range_geometry(value: &ReaderTextRangeGeometry) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.artifact_id, "artifactId")?;
    let mut writer = Writer::message(
        super::READER_TEXT_RANGE_GEOMETRY_WIRE_MAGIC,
        READER_WIRE_VERSION,
    );
    writer.u64(value.artifact_id);
    writer.u32(value.page_index);
    writer.count(value.rects.len(), "text range rect count")?;
    for rect in &value.rects {
        writer.record(|writer| {
            writer.f64(rect.bounds.x, "text rect x")?;
            writer.f64(rect.bounds.y, "text rect y")?;
            writer.f64(rect.bounds.width, "text rect width")?;
            writer.f64(rect.bounds.height, "text rect height")?;
            writer.u32(rect.block_index);
            writer.u32(rect.line_index);
            writer.u32(rect.run_index);
            writer.u32(rect.start_char_index);
            writer.u32(rect.end_char_index);
            Ok(())
        })?;
    }
    writer.finish_message()
}

pub(super) fn page_records(value: &ReaderPageRecords) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.artifact_id, "artifactId")?;
    let mut writer = Writer::message(super::READER_PAGE_RECORDS_WIRE_MAGIC, READER_WIRE_VERSION);
    writer.u64(value.artifact_id);
    artifact::page_records(&mut writer, value)?;
    writer.finish_message()
}

pub(super) fn footnote(value: &ReaderFootnote) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.artifact_id, "artifactId")?;
    let mut writer = Writer::message(super::READER_FOOTNOTE_WIRE_MAGIC, READER_WIRE_VERSION);
    writer.u64(value.artifact_id);
    writer.string(&value.key, "footnote key")?;
    writer.u32(footnote_kind(value.kind));
    writer.string(&value.text, "footnote text")?;
    writer.string(&value.html, "footnote html")?;
    writer.finish_message()
}

const fn footnote_kind(value: ReaderFootnoteKind) -> u32 {
    match value {
        ReaderFootnoteKind::Footnote => 0,
        ReaderFootnoteKind::Endnote => 1,
        ReaderFootnoteKind::Rearnote => 2,
        ReaderFootnoteKind::Note => 3,
    }
}

pub(super) fn resource(value: &ReaderResource) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.artifact_id, "artifactId")?;
    let byte_length = u64::try_from(value.bytes.len())
        .map_err(|_| super::primitives::overflow("resource byte length"))?;
    if byte_length > reader_resource_bytes_max(value.kind) {
        return Err(super::primitives::invalid(
            "resource bytes exceed the resource-kind byte limit",
        ));
    }
    let mut writer = Writer::message(READER_RESOURCE_WIRE_MAGIC, READER_WIRE_VERSION);
    writer.u64(value.artifact_id);
    writer.u32(artifact::resource_kind(value.kind));
    writer.string(&value.href, "resource href")?;
    writer.string(&value.media_type, "resource media type")?;
    writer.blob(&value.bytes, "resource bytes")?;
    writer.option(value.width.as_ref(), |writer, value| {
        writer.u32(*value);
        Ok(())
    })?;
    writer.option(value.height.as_ref(), |writer, value| {
        writer.u32(*value);
        Ok(())
    })?;
    writer.finish_message()
}

fn layout(writer: &mut Writer, value: &ReaderLayout) -> Result<(), ReaderError> {
    writer.record(|writer| {
        writer.f64(value.viewport_width, "viewport width")?;
        writer.f64(value.viewport_height, "viewport height")?;
        writer.f64(value.margin_top, "top margin")?;
        writer.f64(value.margin_right, "right margin")?;
        writer.f64(value.margin_bottom, "bottom margin")?;
        writer.f64(value.margin_left, "left margin")?;
        writer.u32(spread_mode(value.spread_mode));
        writer.bool(value.first_page_alone);
        writer.f64(value.spread_gap, "spread gap")?;
        writer.f64(value.root_font_size, "root font size")?;
        writer.option(value.line_height_override.as_ref(), |writer, value| {
            writer.f64(*value, "line height override")
        })?;
        writer.option(value.font_family_override.as_ref(), |writer, value| {
            writer.string(value, "font family override")
        })?;
        writer.f64(value.render_ratio, "render ratio")?;
        writer.bool(value.line_height_force);
        writer.bool(value.font_family_force);
        writer.option(value.user_stylesheet.as_ref(), |writer, value| {
            writer.string(value, "user stylesheet")
        })?;
        Ok(())
    })
}

pub(super) fn locator(writer: &mut Writer, value: &ReaderLocator) -> Result<(), ReaderError> {
    writer.record(|writer| {
        writer.string(&value.href, "locator href")?;
        writer.option(value.anchor_id.as_ref(), |writer, value| {
            writer.string(value, "locator anchor")
        })?;
        writer.option(value.source_point.as_ref(), source_point)?;
        writer.option(value.source_range.as_ref(), source_range)?;
        writer.option(value.progression.as_ref(), |writer, value| {
            writer.f64(*value, "locator progression")
        })
    })
}

pub(super) fn exact_source_range_request(
    value: &ReaderExactSourceRangeRequest,
) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.session_id, "sessionId")?;
    super::primitives::external_id(value.artifact_id, "artifactId")?;
    let mut writer = Writer::message(
        READER_EXACT_SOURCE_RANGE_REQUEST_WIRE_MAGIC,
        READER_WIRE_VERSION,
    );
    writer.u64(value.session_id);
    writer.u64(value.artifact_id);
    writer.string(&value.href, "exact source range href")?;
    source_range(&mut writer, &value.range)?;
    writer.bool(value.every_page);
    writer.finish_message()
}

const fn exact_source_range_status(value: ReaderExactSourceRangeStatus) -> u32 {
    match value {
        ReaderExactSourceRangeStatus::Resolved => 0,
        ReaderExactSourceRangeStatus::Pending => 1,
        ReaderExactSourceRangeStatus::Unavailable => 2,
    }
}

pub(super) fn exact_source_range_resolution(
    value: &ReaderExactSourceRangeResolution,
) -> Result<Vec<u8>, ReaderError> {
    super::primitives::external_id(value.artifact_id, "artifactId")?;
    let mut writer = Writer::message(
        READER_EXACT_SOURCE_RANGE_RESOLUTION_WIRE_MAGIC,
        READER_WIRE_VERSION,
    );
    writer.u64(value.artifact_id);
    writer.u32(exact_source_range_status(value.status));
    writer.option(value.first_page_index.as_ref(), |writer, page| {
        writer.u32(*page);
        Ok(())
    })?;
    writer.string(&value.selected_text, "exact source range text")?;
    writer.count(value.rects.len(), "exact source rect count")?;
    for rect in &value.rects {
        writer.record(|writer| {
            writer.u32(rect.page_index);
            writer.f64(rect.bounds.x, "exact source rect x")?;
            writer.f64(rect.bounds.y, "exact source rect y")?;
            writer.f64(rect.bounds.width, "exact source rect width")?;
            writer.f64(rect.bounds.height, "exact source rect height")?;
            writer.u32(rect.block_index);
            writer.u32(rect.line_index);
            writer.u32(rect.run_index);
            writer.u32(rect.start_char_index);
            writer.u32(rect.end_char_index);
            Ok(())
        })?;
    }
    writer.finish_message()
}

pub(super) fn source_point(
    writer: &mut Writer,
    value: &ReaderSourcePoint,
) -> Result<(), ReaderError> {
    writer.record(|writer| {
        writer.count(value.node_path.len(), "source point path count")?;
        for part in &value.node_path {
            writer.u32(*part);
        }
        writer.u64(value.text_offset);
        Ok(())
    })
}

pub(super) fn source_range(
    writer: &mut Writer,
    value: &ReaderSourceRange,
) -> Result<(), ReaderError> {
    writer.record(|writer| {
        source_point(writer, &value.start)?;
        source_point(writer, &value.end)
    })
}

pub(super) const fn spread_mode(value: ReaderSpreadMode) -> u32 {
    match value {
        ReaderSpreadMode::Single => 0,
        ReaderSpreadMode::Double => 1,
        ReaderSpreadMode::Scrolled => 2,
    }
}

pub(super) const fn text_profile(value: ReaderTextRenderingProfile) -> u32 {
    match value {
        ReaderTextRenderingProfile::PlatformStringRuns => 0,
        ReaderTextRenderingProfile::PositionedGlyphRuns => 1,
    }
}

const fn adjacent_direction(value: ReaderAdjacentDirection) -> u32 {
    match value {
        ReaderAdjacentDirection::Previous => 0,
        ReaderAdjacentDirection::Next => 1,
    }
}

const fn background_state(value: ReaderBackgroundState) -> u32 {
    match value {
        ReaderBackgroundState::Indexing => 5,
        ReaderBackgroundState::Started => 0,
        ReaderBackgroundState::Advanced => 1,
        ReaderBackgroundState::Reused => 2,
        ReaderBackgroundState::CandidatePending => 3,
        ReaderBackgroundState::Complete => 4,
    }
}

fn validate_optional_external_id(value: Option<u64>, field: &str) -> Result<(), ReaderError> {
    value
        .map(|value| super::primitives::external_id(value, field))
        .transpose()
        .map(|_| ())
}

fn optional_external_id(writer: &mut Writer, value: Option<u64>) {
    match value {
        Some(value) => {
            writer.u32(1);
            writer.u64(value);
        }
        None => {
            writer.u32(0);
            writer.u64(0);
        }
    }
}
