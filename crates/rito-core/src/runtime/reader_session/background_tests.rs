use std::collections::BTreeSet;

use crate::runtime::tests::fixture::{
    cross_chapter_footnote_fixture_epub, source_locator_fixture_epub,
    source_locator_image_fixture_epub,
};

use super::session::READER_LIVE_ARTIFACT_CAP;
use super::*;

/// A page budget no fixture reaches: the publication lays out in one step.
const WHOLE_BOOK: u32 = u32::MAX;

#[test]
fn the_first_artifact_completes_the_footnote_index_without_parsing_other_chapters() {
    // Chapter-local pagination filters footnote asides with the WHOLE
    // publication's target index (a partial prefix paginates the chapter
    // differently from the book table and wedges background adoption),
    // so the first artifact completes the index up front. The index is
    // a light source scan: no other chapter's DOM is parsed and no
    // publication layout runs before the background stream starts it.
    let mut session = super::tests::open_test_session(210, cross_chapter_footnote_fixture_epub())
        .expect("reader session opens");
    let visible = session
        .request_artifact(artifact_request(210, 1, "chapter-1.xhtml"))
        .expect("first chapter resolves");
    assert!(session.publication_footnote_source_scan_count() >= 1);
    assert_eq!(session.publication_revision_count(), 0);
    adopt_initial(&mut session, 210, visible.artifact_id);

    let started = session
        .advance_background_once(background_request(210, visible.artifact_id, WHOLE_BOOK))
        .expect("publication layout starts on the completed index");
    assert_eq!(started.state, ReaderBackgroundState::Started);
}

#[test]
fn a_background_step_lays_out_the_pages_its_budget_allows() {
    // One unit of work per step: the starting call readies the first
    // chapter, each call after it the next chapter and then one page more,
    // and the candidate comes with the call that lays the last page out.
    let mut session = super::tests::open_test_session(209, source_locator_fixture_epub())
        .expect("reader session opens");
    let visible = session
        .request_artifact(artifact_request(209, 1, "chapter.xhtml#point-47"))
        .expect("tail intent resolves locally");
    adopt_initial(&mut session, 209, visible.artifact_id);
    let started = advance_past_indexing(&mut session, 209, visible.artifact_id, 1);
    assert_eq!(started.state, ReaderBackgroundState::Started);
    assert!(
        started.artifact.is_none(),
        "one page does not lay the book out"
    );
    assert_eq!(session.publication_revision_count(), 0);
    let mut steps = 1usize;
    let candidate = loop {
        let step = session
            .advance_background_once(background_request(209, visible.artifact_id, 1))
            .expect("the next page lays out");
        steps += 1;
        assert_eq!(step.state, ReaderBackgroundState::Advanced);
        if let Some(candidate) = step.artifact {
            break candidate;
        }
        assert!(steps < 10_000, "the book never finished laying out");
    };
    let pages = candidate
        .book_page_count
        .expect("the candidate carries the book's page count");
    assert_eq!(
        steps,
        session.chapter_count() + pages as usize,
        "each step readied exactly one chapter, then laid exactly one page out"
    );
    assert_eq!(session.publication_revision_count(), 1);
    release_all(&mut session, [visible.artifact_id, candidate.artifact_id]);
}

#[test]
fn background_start_paginates_the_whole_book_in_one_pass() {
    // With a budget the book fits in, the starting background call
    // already carries the handoff candidate, and the next call parks on
    // it instead of advancing further versions.
    let mut session = super::tests::open_test_session(201, source_locator_fixture_epub())
        .expect("reader session opens");
    let visible = session
        .request_artifact(artifact_request(201, 1, "chapter.xhtml#point-47"))
        .expect("tail intent resolves locally");
    adopt_initial(&mut session, 201, visible.artifact_id);

    let started = advance_past_indexing(&mut session, 201, visible.artifact_id, WHOLE_BOOK);
    assert_eq!(started.state, ReaderBackgroundState::Started);
    let candidate = started
        .artifact
        .expect("whole-book pagination lands with the starting call");
    assert!(candidate.book_page_count.is_some());
    assert_eq!(session.publication_revision_count(), 1);
    let version = publication_version(&session);

    let parked = session
        .advance_background_once(background_request(201, visible.artifact_id, WHOLE_BOOK))
        .expect("a further background call parks on the candidate");
    assert_eq!(parked.state, ReaderBackgroundState::CandidatePending);
    assert!(parked.artifact.is_none());
    assert_eq!(publication_version(&session), version);

    release_all(&mut session, [visible.artifact_id, candidate.artifact_id]);
    assert_eq!(
        session
            .dispose()
            .expect("session disposes")
            .released_artifacts,
        0
    );
}

#[test]
fn newer_seek_makes_old_background_guards_stale_without_mutating_refs_or_intent() {
    let mut session = super::tests::open_test_session(202, source_locator_fixture_epub())
        .expect("reader session opens");
    let old_visible = session
        .request_artifact(artifact_request(202, 1, "chapter.xhtml#point-47"))
        .expect("old seek resolves");
    adopt_initial(&mut session, 202, old_visible.artifact_id);
    let pending_background = advance_to_candidate(&mut session, 202, old_visible.artifact_id, 64)
        .artifact
        .expect("old intent produces a background candidate");

    let current = session
        .request_artifact(artifact_request(202, 2, "chapter.xhtml#point-40"))
        .expect("newer seek produces a foreground candidate");
    assert_eq!(
        session.visible_artifact_id(),
        Some(old_visible.artifact_id),
        "request completion alone must not replace the visible artifact"
    );
    let live_before_foreground_adoption = session.live_artifact_count();
    let version_before_foreground_adoption = publication_version(&session);
    let blocked_advance = session
        .advance_background_once(background_request(202, old_visible.artifact_id, WHOLE_BOOK))
        .expect_err("background advancement yields to a pending foreground candidate");
    assert_eq!(blocked_advance.kind, ReaderErrorKind::StaleRequest);
    let blocked_handoff = session
        .adopt_background_candidate(ReaderBackgroundHandoff {
            session_id: 202,
            expected_visible_artifact_id: old_visible.artifact_id,
            candidate_artifact_id: pending_background.artifact_id,
        })
        .expect_err("background adoption cannot supersede a foreground candidate");
    assert_eq!(blocked_handoff.kind, ReaderErrorKind::StaleRequest);
    assert_eq!(
        session.foreground_candidate_artifact_id(),
        Some(current.artifact_id)
    );
    assert_eq!(
        session.live_artifact_count(),
        live_before_foreground_adoption
    );
    assert_eq!(
        publication_version(&session),
        version_before_foreground_adoption
    );
    adopt_replacement(
        &mut session,
        202,
        old_visible.artifact_id,
        current.artifact_id,
    );
    let live_before = session.live_artifact_count();
    let revisions_before = session.publication_revision_count();
    let version_before = publication_version(&session);

    let stale_background = session
        .advance_background_once(background_request(202, old_visible.artifact_id, WHOLE_BOOK))
        .expect_err("old visible guard is stale");
    assert_eq!(stale_background.kind, ReaderErrorKind::StaleRequest);
    let stale_handoff = session
        .adopt_background_candidate(ReaderBackgroundHandoff {
            session_id: 202,
            expected_visible_artifact_id: old_visible.artifact_id,
            candidate_artifact_id: old_visible.artifact_id,
        })
        .expect_err("old seek cannot adopt into the current intent");
    assert_eq!(stale_handoff.kind, ReaderErrorKind::StaleRequest);
    assert_eq!(session.live_artifact_count(), live_before);
    assert_eq!(session.publication_revision_count(), revisions_before);
    assert_eq!(publication_version(&session), version_before);

    let current_step = session
        .advance_background_once(background_request(202, current.artifact_id, WHOLE_BOOK))
        .expect("current intent remains usable");
    assert_eq!(current_step.intent_request_id, 2);
    assert_eq!(current_step.replaces_artifact_id, current.artifact_id);

    let mut artifact_ids = vec![old_visible.artifact_id, current.artifact_id];
    artifact_ids.push(pending_background.artifact_id);
    artifact_ids.extend(current_step.artifact.map(|artifact| artifact.artifact_id));
    release_all(&mut session, artifact_ids);
    assert_eq!(
        session
            .dispose()
            .expect("session disposes")
            .released_artifacts,
        0
    );
}

#[test]
fn background_candidate_adoption_is_cas_and_keeps_replaced_artifact_live() {
    let mut session = super::tests::open_test_session(203, source_locator_fixture_epub())
        .expect("reader session opens");
    let local = session
        .request_artifact(artifact_request(203, 1, "chapter.xhtml#point-0"))
        .expect("local first frame resolves");
    adopt_initial(&mut session, 203, local.artifact_id);
    let candidate_step = advance_to_candidate(&mut session, 203, local.artifact_id, 64);
    let candidate = candidate_step.artifact.expect("handoff candidate exists");
    assert_eq!(candidate_step.intent_request_id, 1);
    assert_eq!(candidate_step.replaces_artifact_id, local.artifact_id);
    assert_eq!(session.live_artifact_count(), 2);

    let wrong = session
        .adopt_background_candidate(ReaderBackgroundHandoff {
            session_id: 203,
            expected_visible_artifact_id: local.artifact_id,
            candidate_artifact_id: local.artifact_id,
        })
        .expect_err("a non-pending artifact is not a handoff candidate");
    assert_eq!(wrong.kind, ReaderErrorKind::StaleRequest);
    assert_eq!(session.live_artifact_count(), 2);

    let handoff = ReaderBackgroundHandoff {
        session_id: 203,
        expected_visible_artifact_id: local.artifact_id,
        candidate_artifact_id: candidate.artifact_id,
    };
    let ack = session
        .adopt_background_candidate(handoff)
        .expect("matching candidate adopts atomically");
    assert_eq!(ack.intent_request_id, 1);
    assert_eq!(ack.replaced_artifact_id, local.artifact_id);
    assert_eq!(ack.visible_artifact_id, candidate.artifact_id);
    assert_eq!(
        session.live_artifact_count(),
        2,
        "adoption must not release the old local artifact behind the host"
    );

    let repeated = session
        .adopt_background_candidate(handoff)
        .expect_err("the same CAS cannot be applied twice");
    assert_eq!(repeated.kind, ReaderErrorKind::StaleRequest);
    let no_longer_pending = session
        .adopt_background_candidate(ReaderBackgroundHandoff {
            session_id: 203,
            expected_visible_artifact_id: candidate.artifact_id,
            candidate_artifact_id: candidate.artifact_id,
        })
        .expect_err("adopted artifact is no longer pending");
    assert_eq!(no_longer_pending.kind, ReaderErrorKind::StaleRequest);
    assert_eq!(session.live_artifact_count(), 2);

    assert!(session
        .release_artifact(local.artifact_id)
        .expect("host releases replaced local artifact"));
    assert_eq!(session.live_artifact_count(), 1);
    assert!(session
        .release_artifact(candidate.artifact_id)
        .expect("host releases adopted publication artifact"));
    assert_eq!(
        session
            .dispose()
            .expect("session disposes")
            .released_artifacts,
        0
    );
}

#[test]
fn releasing_current_visible_fails_closed_without_orphaning_background_candidate() {
    let mut session = super::tests::open_test_session(208, source_locator_fixture_epub())
        .expect("reader session opens");
    let visible = session
        .request_artifact(artifact_request(208, 1, "chapter.xhtml#point-0"))
        .expect("initial foreground candidate resolves");
    adopt_initial(&mut session, 208, visible.artifact_id);
    let pending = advance_to_candidate(&mut session, 208, visible.artifact_id, 64)
        .artifact
        .expect("background candidate exists");
    assert_eq!(session.live_artifact_count(), 2);

    assert!(session
        .release_artifact(visible.artifact_id)
        .expect("current visible artifact releases"));
    assert!(!session.has_visible_intent());
    assert_eq!(session.visible_artifact_id(), None);
    let background = session
        .advance_background_once(background_request(208, visible.artifact_id, WHOLE_BOOK))
        .expect_err("released visible intent cannot schedule background work");
    assert_eq!(background.kind, ReaderErrorKind::InvalidRequest);
    let handoff = session
        .adopt_background_candidate(ReaderBackgroundHandoff {
            session_id: 208,
            expected_visible_artifact_id: visible.artifact_id,
            candidate_artifact_id: pending.artifact_id,
        })
        .expect_err("pending background handoff fails closed with no visible intent");
    assert_eq!(handoff.kind, ReaderErrorKind::InvalidRequest);
    assert_eq!(session.live_artifact_count(), 1);
    assert!(session
        .release_artifact(pending.artifact_id)
        .expect("host can still release the independently owned candidate"));
    assert_eq!(session.live_artifact_count(), 0);
    assert_eq!(
        session
            .dispose()
            .expect("session disposes publication owner")
            .released_artifacts,
        0
    );
}

#[test]
fn adopted_publication_keeps_advancing_and_owns_adjacent_resources_and_disposal() {
    let mut session = super::tests::open_test_session(204, source_locator_image_fixture_epub())
        .expect("reader session opens");
    let local = session
        .request_artifact(artifact_request(204, 1, "chapter.xhtml#point-0"))
        .expect("image-bearing local frame resolves");
    adopt_initial(&mut session, 204, local.artifact_id);
    let candidate = advance_to_candidate(&mut session, 204, local.artifact_id, 1)
        .artifact
        .expect("publication candidate exists");
    session
        .adopt_background_candidate(ReaderBackgroundHandoff {
            session_id: 204,
            expected_visible_artifact_id: local.artifact_id,
            candidate_artifact_id: candidate.artifact_id,
        })
        .expect("publication candidate adopts");

    let image = candidate
        .resources
        .iter()
        .find(|resource| resource.kind == ReaderResourceKind::Image)
        .expect("candidate declares the fixture image")
        .clone();
    let resource = session
        .read_resource(candidate.artifact_id, image.kind, &image.href)
        .expect("adopted publication artifact owns its resource");
    assert!(!resource.bytes.is_empty());

    // The publication paginated whole at start; a post-adoption call
    // reports completion with nothing further to offer.
    let step = session
        .advance_background_once(background_request(204, candidate.artifact_id, WHOLE_BOOK))
        .expect("post-adoption background call resolves");
    assert_eq!(step.state, ReaderBackgroundState::Complete);
    assert!(candidate.book_page_count.is_some());
    if let Some(final_candidate) = step.artifact {
        session
            .release_artifact(final_candidate.artifact_id)
            .expect("the completion candidate releases");
    }

    let next = session
        .request_adjacent(adjacent_request(
            204,
            2,
            candidate.artifact_id,
            ReaderAdjacentDirection::Next,
        ))
        .expect("published adjacent spread projects without local reflow");
    assert_eq!(next.revision_id, candidate.revision_id);
    assert_ne!(next.artifact_id, candidate.artifact_id);

    assert!(session
        .release_artifact(local.artifact_id)
        .expect("replaced local artifact releases explicitly"));
    assert!(session
        .release_artifact(candidate.artifact_id)
        .expect("publication source artifact releases independently"));
    let disposed = session
        .dispose()
        .expect("remaining publication sibling disposes");
    assert_eq!(disposed.released_artifacts, 1);
}

#[test]
fn foreground_adjacent_replaces_intent_and_stales_old_background_request() {
    let mut session = super::tests::open_test_session(205, source_locator_fixture_epub())
        .expect("reader session opens");
    let first = session
        .request_artifact(artifact_request(205, 1, "chapter.xhtml#point-0"))
        .expect("first local artifact resolves");
    adopt_initial(&mut session, 205, first.artifact_id);
    let old_step = advance_past_indexing(&mut session, 205, first.artifact_id, WHOLE_BOOK);
    let old_candidates = old_step
        .artifact
        .as_ref()
        .map(|artifact| artifact.artifact_id)
        .into_iter()
        .collect::<Vec<_>>();

    let next = session
        .request_adjacent(adjacent_request(
            205,
            2,
            first.artifact_id,
            ReaderAdjacentDirection::Next,
        ))
        .expect("foreground adjacent spread produces a candidate");
    assert_eq!(session.visible_artifact_id(), Some(first.artifact_id));
    let live_before_blocked_background = session.live_artifact_count();
    let version_before_blocked_background = publication_version(&session);
    let before_adoption_error = session
        .advance_background_once(background_request(205, first.artifact_id, WHOLE_BOOK))
        .expect_err("background work must yield to the pending foreground candidate");
    assert_eq!(before_adoption_error.kind, ReaderErrorKind::StaleRequest);
    assert_eq!(
        session.live_artifact_count(),
        live_before_blocked_background
    );
    assert_eq!(
        publication_version(&session),
        version_before_blocked_background
    );
    adopt_replacement(&mut session, 205, first.artifact_id, next.artifact_id);
    let live_before_stale = session.live_artifact_count();
    let version_before_stale = publication_version(&session);
    let stale = session
        .advance_background_once(background_request(205, first.artifact_id, WHOLE_BOOK))
        .expect_err("old foreground artifact no longer guards background work");
    assert_eq!(stale.kind, ReaderErrorKind::StaleRequest);
    assert_eq!(session.live_artifact_count(), live_before_stale);
    assert_eq!(publication_version(&session), version_before_stale);

    let current_step = session
        .advance_background_once(background_request(205, next.artifact_id, WHOLE_BOOK))
        .expect("adjacent artifact owns the current intent");
    assert_eq!(current_step.intent_request_id, 2);
    assert_eq!(current_step.replaces_artifact_id, next.artifact_id);

    let mut ids = vec![first.artifact_id, next.artifact_id];
    ids.extend(old_candidates);
    ids.extend(current_step.artifact.map(|artifact| artifact.artifact_id));
    release_all(&mut session, ids);
    assert_eq!(
        session
            .dispose()
            .expect("session disposes")
            .released_artifacts,
        0
    );
}

#[test]
fn same_layout_seek_reuses_existing_publication_without_another_quantum() {
    let mut session = super::tests::open_test_session(206, source_locator_fixture_epub())
        .expect("reader session opens");
    let first_local = session
        .request_artifact(artifact_request(206, 1, "chapter.xhtml#point-47"))
        .expect("tail local artifact resolves");
    adopt_initial(&mut session, 206, first_local.artifact_id);
    let first_publication = advance_to_candidate(&mut session, 206, first_local.artifact_id, 64)
        .artifact
        .expect("first publication candidate exists");
    session
        .adopt_background_candidate(ReaderBackgroundHandoff {
            session_id: 206,
            expected_visible_artifact_id: first_local.artifact_id,
            candidate_artifact_id: first_publication.artifact_id,
        })
        .expect("first publication candidate adopts");
    assert!(session
        .release_artifact(first_local.artifact_id)
        .expect("old local artifact releases"));

    let second_local = session
        .request_artifact(artifact_request(206, 2, "chapter.xhtml#point-10"))
        .expect("same-layout seek resolves locally");
    adopt_replacement(
        &mut session,
        206,
        first_publication.artifact_id,
        second_local.artifact_id,
    );
    let version_before = publication_version(&session);
    let reused = session
        .advance_background_once(background_request(
            206,
            second_local.artifact_id,
            WHOLE_BOOK,
        ))
        .expect("covered locator reuses the existing publication");
    assert_eq!(reused.state, ReaderBackgroundState::Reused);
    assert_eq!(reused.intent_request_id, 2);
    assert_eq!(reused.replaces_artifact_id, second_local.artifact_id);
    let reused_artifact = reused.artifact.expect("reuse returns a handoff candidate");
    assert_eq!(reused_artifact.revision_id, first_publication.revision_id);
    assert_eq!(session.publication_revision_count(), 1);
    assert_eq!(publication_version(&session), version_before);

    release_all(
        &mut session,
        [
            first_publication.artifact_id,
            second_local.artifact_id,
            reused_artifact.artifact_id,
        ],
    );
    assert_eq!(
        session
            .dispose()
            .expect("session disposes")
            .released_artifacts,
        0
    );
}

#[test]
fn live_artifact_cap_requires_and_then_consumes_one_candidate_reserve() {
    let mut session = super::tests::open_test_session(207, source_locator_fixture_epub())
        .expect("reader session opens");
    let mut locals = Vec::new();
    for request_id in 1..=u64::from(READER_LIVE_ARTIFACT_CAP) {
        locals.push(
            session
                .request_artifact(artifact_request(207, request_id, "chapter.xhtml#point-0"))
                .expect("foreground artifact fits the live cap"),
        );
    }
    adopt_initial(
        &mut session,
        207,
        locals.last().expect("latest local").artifact_id,
    );
    assert_eq!(session.live_artifact_count(), READER_LIVE_ARTIFACT_CAP);

    let no_reserve = session
        .advance_background_once(background_request(
            207,
            locals.last().expect("latest local").artifact_id,
            WHOLE_BOOK,
        ))
        .expect_err("background candidate cannot exceed the live cap");
    assert_eq!(no_reserve.kind, ReaderErrorKind::InvalidRequest);
    assert_eq!(session.publication_revision_count(), 0);
    assert_eq!(session.live_artifact_count(), READER_LIVE_ARTIFACT_CAP);

    assert!(session
        .release_artifact(locals[0].artifact_id)
        .expect("host opens one candidate reserve"));
    let latest = locals.last().expect("latest local");
    let candidate_step = advance_to_candidate(&mut session, 207, latest.artifact_id, 64);
    let candidate = candidate_step
        .artifact
        .expect("reserve holds one candidate");
    assert_eq!(session.live_artifact_count(), READER_LIVE_ARTIFACT_CAP);
    assert_eq!(session.publication_revision_count(), 1);

    let pending = session
        .advance_background_once(background_request(207, latest.artifact_id, WHOLE_BOOK))
        .expect("pending candidate does not allocate a duplicate");
    assert_eq!(pending.state, ReaderBackgroundState::CandidatePending);
    assert!(pending.artifact.is_none());
    assert_eq!(session.live_artifact_count(), READER_LIVE_ARTIFACT_CAP);

    let next_request_id = u64::from(READER_LIVE_ARTIFACT_CAP) + 1;
    let capped_foreground = session
        .request_artifact(artifact_request(
            207,
            next_request_id,
            "chapter.xhtml#point-1",
        ))
        .expect_err("foreground cannot exceed the live cap");
    assert_eq!(capped_foreground.kind, ReaderErrorKind::InvalidRequest);
    assert!(session
        .release_artifact(candidate.artifact_id)
        .expect("candidate reserve releases explicitly"));
    let fifth = session
        .request_artifact(artifact_request(
            207,
            next_request_id,
            "chapter.xhtml#point-1",
        ))
        .expect("capacity failure does not consume the request id");

    let mut ids = locals
        .iter()
        .skip(1)
        .map(|artifact| artifact.artifact_id)
        .collect::<Vec<_>>();
    ids.push(fifth.artifact_id);
    release_all(&mut session, ids);
    assert_eq!(
        session
            .dispose()
            .expect("session disposes")
            .released_artifacts,
        0
    );
}

fn artifact_request(session_id: u64, request_id: u64, href: &str) -> ReaderArtifactRequest {
    ReaderArtifactRequest {
        session_id,
        request_id,
        layout: ReaderLayout {
            render_ratio: 1.0,
            viewport_width: 420.0,
            viewport_height: 640.0,
            margin_top: 24.0,
            margin_right: 24.0,
            margin_bottom: 24.0,
            margin_left: 24.0,
            spread_mode: ReaderSpreadMode::Single,
            first_page_alone: true,
            spread_gap: 0.0,
            root_font_size: 16.0,
            line_height_override: None,
            font_family_override: None,
            line_height_force: true,
            font_family_force: true,
            user_stylesheet: None,
        },
        locator: ReaderLocator {
            href: href.to_owned(),
            anchor_id: None,
            source_point: None,
            source_range: None,
            progression: None,
        },
        text_profile: ReaderTextRenderingProfile::PlatformStringRuns,
    }
}

fn adjacent_request(
    session_id: u64,
    request_id: u64,
    from_artifact_id: u64,
    direction: ReaderAdjacentDirection,
) -> ReaderAdjacentRequest {
    ReaderAdjacentRequest {
        session_id,
        request_id,
        from_artifact_id,
        direction,
    }
}

fn background_request(
    session_id: u64,
    expected_visible_artifact_id: u64,
    max_pages_per_quantum: u32,
) -> ReaderBackgroundRequest {
    ReaderBackgroundRequest {
        session_id,
        expected_visible_artifact_id,
        max_pages_per_quantum,
    }
}

fn adopt_initial(session: &mut ReaderSession, session_id: u64, candidate_artifact_id: u64) {
    let ack = session
        .adopt_foreground_candidate(ReaderForegroundHandoff {
            session_id,
            expected_visible_artifact_id: None,
            candidate_artifact_id,
        })
        .expect("initial foreground candidate adopts");
    assert_eq!(ack.replaced_artifact_id, None);
    assert_eq!(ack.visible_artifact_id, candidate_artifact_id);
}

fn adopt_replacement(
    session: &mut ReaderSession,
    session_id: u64,
    expected_visible_artifact_id: u64,
    candidate_artifact_id: u64,
) {
    let ack = session
        .adopt_foreground_candidate(ReaderForegroundHandoff {
            session_id,
            expected_visible_artifact_id: Some(expected_visible_artifact_id),
            candidate_artifact_id,
        })
        .expect("replacement foreground candidate adopts");
    assert_eq!(ack.replaced_artifact_id, Some(expected_visible_artifact_id));
    assert_eq!(ack.visible_artifact_id, candidate_artifact_id);
}

fn advance_to_candidate(
    session: &mut ReaderSession,
    session_id: u64,
    visible_artifact_id: u64,
    max_pages_per_quantum: u32,
) -> ReaderBackgroundAdvance {
    for _ in 0..256 {
        let step = session
            .advance_background_once(background_request(
                session_id,
                visible_artifact_id,
                max_pages_per_quantum,
            ))
            .expect("background step succeeds");
        if step.artifact.is_some() {
            return step;
        }
        assert_ne!(
            step.state,
            ReaderBackgroundState::Complete,
            "publication completed without covering the canonical visible locator"
        );
    }
    panic!("background did not produce a candidate within the fixture bound");
}

fn advance_past_indexing(
    session: &mut ReaderSession,
    session_id: u64,
    visible_artifact_id: u64,
    max_pages_per_quantum: u32,
) -> ReaderBackgroundAdvance {
    for _ in 0..256 {
        let step = session
            .advance_background_once(background_request(
                session_id,
                visible_artifact_id,
                max_pages_per_quantum,
            ))
            .expect("background index/layout step succeeds");
        if step.state != ReaderBackgroundState::Indexing {
            return step;
        }
        assert!(step.artifact.is_none());
        assert_eq!(session.publication_revision_count(), 0);
    }
    panic!("background indexing did not complete within the fixture bound");
}

fn publication_version(session: &ReaderSession) -> u32 {
    session
        .active_publication_revision_version()
        .expect("active publication revision exists")
}

fn release_all(session: &mut ReaderSession, artifact_ids: impl IntoIterator<Item = u64>) {
    for artifact_id in artifact_ids.into_iter().collect::<BTreeSet<_>>() {
        assert!(session
            .release_artifact(artifact_id)
            .expect("live artifact releases"));
    }
}

fn plate_adjacent(
    session_id: u64,
    request_id: u64,
    from_artifact_id: u64,
    direction: ReaderAdjacentDirection,
) -> ReaderAdjacentRequest {
    ReaderAdjacentRequest {
        session_id,
        request_id,
        from_artifact_id,
        direction,
    }
}

#[test]
fn publication_turns_cross_image_only_plates_in_both_directions() {
    use crate::runtime::tests::fixture::image_plate_fixture_epub;
    let mut session = super::tests::open_test_session(220, image_plate_fixture_epub())
        .expect("reader session opens");
    let visible = session
        .request_artifact(artifact_request(220, 1, "chapter-0.xhtml"))
        .expect("first chapter resolves");
    adopt_initial(&mut session, 220, visible.artifact_id);

    let candidate = advance_to_candidate(&mut session, 220, visible.artifact_id, 64)
        .artifact
        .expect("publication produces a handoff candidate");
    session
        .adopt_background_candidate(ReaderBackgroundHandoff {
            session_id: 220,
            expected_visible_artifact_id: visible.artifact_id,
            candidate_artifact_id: candidate.artifact_id,
        })
        .expect("publication candidate adopts");
    // Finish publication layout so every spread is published.
    for _ in 0..256 {
        let step = session
            .advance_background_once(background_request(220, candidate.artifact_id, WHOLE_BOOK))
            .expect("background completes");
        if step.state == ReaderBackgroundState::Complete {
            break;
        }
    }

    // Turn forward through the image-only plate to the last chapter,
    // then all the way back. Every spread must publish an artifact —
    // text-free plates included (the durable-anchor fallback).
    let mut current = candidate.clone();
    let mut request_id = 100;
    let mut forward = Vec::new();
    loop {
        let step = session.request_adjacent(plate_adjacent(
            220,
            request_id,
            current.artifact_id,
            ReaderAdjacentDirection::Next,
        ));
        request_id += 1;
        match step {
            Ok(next) => {
                adopt_replacement(&mut session, 220, current.artifact_id, next.artifact_id);
                session
                    .release_artifact(current.artifact_id)
                    .expect("old spread releases");
                forward.push(next.local_spread_index);
                current = next;
            }
            Err(error) => {
                assert_eq!(
                    error.kind,
                    ReaderErrorKind::TargetNotPublished,
                    "forward turn must only stop at the publication boundary: {error:?}"
                );
                assert!(error.message.contains("terminal"), "{error:?}");
                break;
            }
        }
    }
    assert!(
        forward.len() >= 2,
        "the book must span the plate: {forward:?}"
    );

    loop {
        let step = session.request_adjacent(plate_adjacent(
            220,
            request_id,
            current.artifact_id,
            ReaderAdjacentDirection::Previous,
        ));
        request_id += 1;
        match step {
            Ok(previous) => {
                adopt_replacement(&mut session, 220, current.artifact_id, previous.artifact_id);
                session
                    .release_artifact(current.artifact_id)
                    .expect("old spread releases");
                current = previous;
            }
            Err(error) => {
                assert_eq!(
                    error.kind,
                    ReaderErrorKind::TargetNotPublished,
                    "backward turn must only stop at the publication boundary: {error:?}"
                );
                assert!(error.message.contains("terminal"), "{error:?}");
                break;
            }
        }
    }
    assert_eq!(current.local_spread_index, 0);
}

#[test]
fn peek_and_fast_commit_work_from_publication_artifacts() {
    use crate::runtime::tests::fixture::image_plate_fixture_epub;
    let mut session = super::tests::open_test_session(221, image_plate_fixture_epub())
        .expect("reader session opens");
    let visible = session
        .request_artifact(artifact_request(221, 1, "chapter-0.xhtml"))
        .expect("first chapter resolves");
    adopt_initial(&mut session, 221, visible.artifact_id);
    let candidate = advance_to_candidate(&mut session, 221, visible.artifact_id, 64)
        .artifact
        .expect("publication produces a handoff candidate");
    session
        .adopt_background_candidate(ReaderBackgroundHandoff {
            session_id: 221,
            expected_visible_artifact_id: visible.artifact_id,
            candidate_artifact_id: candidate.artifact_id,
        })
        .expect("publication candidate adopts");

    // The adopted spread's neighbor may not be laid out by the
    // background pump yet — peek must reach it on its own, exactly like
    // a forward turn would.
    let peeked = session
        .peek_adjacent(plate_adjacent(
            221,
            50,
            candidate.artifact_id,
            ReaderAdjacentDirection::Next,
        ))
        .expect("publication neighbor peeks");
    assert_eq!(peeked.local_spread_index, candidate.local_spread_index + 1);

    let ack = session
        .commit_peeked_artifact(ReaderForegroundHandoff {
            session_id: 221,
            expected_visible_artifact_id: Some(candidate.artifact_id),
            candidate_artifact_id: peeked.artifact_id,
        })
        .expect("peeked publication artifact commits");
    assert_eq!(ack.visible_artifact_id, peeked.artifact_id);
    assert_eq!(ack.replaced_artifact_id, Some(candidate.artifact_id));

    let back = session
        .peek_adjacent(plate_adjacent(
            221,
            51,
            peeked.artifact_id,
            ReaderAdjacentDirection::Previous,
        ))
        .expect("previous publication neighbor peeks");
    assert_eq!(back.local_spread_index, candidate.local_spread_index);
}

#[test]
fn publication_artifacts_number_pages_book_wide() {
    use crate::runtime::tests::fixture::image_plate_fixture_epub;
    let mut session = super::tests::open_test_session(222, image_plate_fixture_epub())
        .expect("reader session opens");
    let visible = session
        .request_artifact(artifact_request(222, 1, "chapter-0.xhtml"))
        .expect("first chapter resolves");
    // Before the whole-book layout exists there is no book numbering.
    assert_eq!(visible.book_page_index, None);
    assert_eq!(visible.book_page_count, None);
    adopt_initial(&mut session, 222, visible.artifact_id);

    let candidate = advance_to_candidate(&mut session, 222, visible.artifact_id, 64)
        .artifact
        .expect("publication produces a handoff candidate");
    // The publication candidate is book-wide numbered from the start;
    // the total only appears once its layout is complete.
    assert_eq!(candidate.book_page_index, Some(0));
    session
        .adopt_background_candidate(ReaderBackgroundHandoff {
            session_id: 222,
            expected_visible_artifact_id: visible.artifact_id,
            candidate_artifact_id: candidate.artifact_id,
        })
        .expect("publication candidate adopts");
    for _ in 0..256 {
        let step = session
            .advance_background_once(background_request(222, candidate.artifact_id, WHOLE_BOOK))
            .expect("background advances");
        if step.state == ReaderBackgroundState::Complete {
            break;
        }
    }

    let second = session
        .request_adjacent(plate_adjacent(
            222,
            60,
            candidate.artifact_id,
            ReaderAdjacentDirection::Next,
        ))
        .expect("next spread resolves");
    let count = second
        .book_page_count
        .expect("a completed publication publishes its page count");
    assert!(count >= 2, "{count}");
    assert_eq!(second.book_page_index, Some(1));
    assert!(
        second.book_page_index.is_some_and(|index| index < count),
        "book page index must fall inside the book: {second:?}"
    );
}

#[test]
fn the_first_publication_candidate_carries_the_book_page_count() {
    use crate::runtime::tests::fixture::many_chapter_fixture_epub;
    // The publication paginates whole in one pass, so the very first
    // handoff candidate already numbers the reader's page against the
    // final book total — no page turn, no waiting for completion.
    let mut session = super::tests::open_test_session(223, many_chapter_fixture_epub(24))
        .expect("reader session opens");
    let visible = session
        .request_artifact(artifact_request(223, 1, "chapter-0.xhtml"))
        .expect("first chapter resolves");
    adopt_initial(&mut session, 223, visible.artifact_id);
    let candidate = advance_to_candidate(&mut session, 223, visible.artifact_id, 64)
        .artifact
        .expect("publication produces a handoff candidate");
    let total = candidate
        .book_page_count
        .expect("the first candidate carries the book page count");
    assert!(total >= 24, "{total}");
    assert!(candidate.book_page_index.is_some());
    session
        .adopt_background_candidate(ReaderBackgroundHandoff {
            session_id: 223,
            expected_visible_artifact_id: visible.artifact_id,
            candidate_artifact_id: candidate.artifact_id,
        })
        .expect("publication candidate adopts");
}

#[test]
fn every_publication_candidate_locator_describes_the_page_it_draws() {
    use crate::runtime::tests::fixture::many_chapter_fixture_epub;
    // A candidate used to echo the request's locator onto whatever
    // spread pagination happened to resolve, so two handoffs could
    // carry identical locators while drawing different pages — a host
    // gating on "same locator, safe to adopt" would be swapped onto
    // another page with no way to see it.
    let mut session = super::tests::open_test_session(224, many_chapter_fixture_epub(24))
        .expect("reader session opens");
    let visible = session
        .request_artifact(artifact_request(224, 1, "chapter-0.xhtml"))
        .expect("first chapter resolves");
    adopt_initial(&mut session, 224, visible.artifact_id);

    let mut adopted = visible;
    let mut handoffs = 0;
    for _ in 0..512 {
        let step = session
            .advance_background_once(background_request(224, adopted.artifact_id, WHOLE_BOOK))
            .expect("background advances");
        let Some(candidate) = step.artifact else {
            if step.state == ReaderBackgroundState::Complete {
                break;
            }
            continue;
        };
        handoffs += 1;

        // The invariant: the locator must be the reading anchor of the
        // page the candidate actually draws. Resolving it back has to
        // land on the candidate's own spread.
        let reresolved = session
            .request_artifact(ReaderArtifactRequest {
                request_id: 900 + handoffs,
                locator: candidate.locator.clone(),
                ..artifact_request(224, 900 + handoffs, "chapter-0.xhtml")
            })
            .expect("the candidate's own locator resolves");
        assert_eq!(
            first_page_text(&session, &reresolved),
            first_page_text(&session, &candidate),
            "a candidate's locator must describe the page it draws"
        );
        session
            .release_artifact(reresolved.artifact_id)
            .expect("probe releases");

        // And the handoff says whether adopting moves the reader.
        let moved = step.moves_visible_content;
        let same_text =
            first_page_text(&session, &adopted) == first_page_text(&session, &candidate);
        assert_eq!(
            moved, !same_text,
            "movesVisibleContent must match what the reader would see"
        );

        session
            .adopt_background_candidate(ReaderBackgroundHandoff {
                session_id: 224,
                expected_visible_artifact_id: adopted.artifact_id,
                candidate_artifact_id: candidate.artifact_id,
            })
            .expect("candidate adopts");
        session
            .release_artifact(adopted.artifact_id)
            .expect("outgoing artifact releases");
        adopted = candidate;
    }
    assert!(handoffs > 0, "the pump must hand off at least once");
}

#[test]
fn no_handoff_ever_moves_the_reader() {
    use crate::runtime::tests::fixture::many_chapter_fixture_epub;
    // The invariant the host gates on. A candidate resolved onto the
    // frontier spread is not stable — content still flows into it — and
    // the completion handoff must republish the page the reader is on
    // rather than re-resolving where they entered the book. Both used
    // to move the reader, in either order depending on where the
    // frontier happened to be.
    for start in ["chapter-0.xhtml", "chapter-11.xhtml", "chapter-22.xhtml"] {
        let mut session = super::tests::open_test_session(226, many_chapter_fixture_epub(24))
            .expect("reader session opens");
        let visible = session
            .request_artifact(artifact_request(226, 1, start))
            .expect("chapter resolves");
        adopt_initial(&mut session, 226, visible.artifact_id);

        let mut current = visible;
        let mut handoffs = 0;
        for _ in 0..4096 {
            let step = session
                .advance_background_once(background_request(226, current.artifact_id, WHOLE_BOOK))
                .expect("background advances");
            if let Some(candidate) = step.artifact {
                handoffs += 1;
                assert!(
                    !step.moves_visible_content,
                    "{start}: handoff {handoffs} moved the reader"
                );
                assert_eq!(
                    first_page_text(&session, &candidate),
                    first_page_text(&session, &current),
                    "{start}: handoff {handoffs} drew different content"
                );
                session
                    .adopt_background_candidate(ReaderBackgroundHandoff {
                        session_id: 226,
                        expected_visible_artifact_id: current.artifact_id,
                        candidate_artifact_id: candidate.artifact_id,
                    })
                    .expect("candidate adopts");
                session
                    .release_artifact(current.artifact_id)
                    .expect("outgoing releases");
                current = candidate;
            }
            if step.state == ReaderBackgroundState::Complete && handoffs > 0 {
                break;
            }
        }
        assert!(handoffs > 0, "{start}: the pump must hand off");
        // Reaching the book page count is the point of the last one.
        assert!(
            current.book_page_count.is_some(),
            "{start}: the reader ends up with a book page count"
        );
    }
}

#[test]
fn a_mid_book_candidate_paints_the_same_page_as_the_visible_chapter_local_artifact() {
    // The chapter-local build must filter footnote asides with the WHOLE
    // publication's target index, like the book table does. A partial
    // prefix left another chapter's referenced aside in the flow, the
    // chapter paginated differently from the same chapter in the book
    // table, and every background candidate read as "moves the reader" —
    // the host dropped candidates forever and navigation wedged.
    let mut session = super::tests::open_test_session(298, cross_chapter_footnote_fixture_epub())
        .expect("reader session opens");
    let visible = session
        .request_artifact(artifact_request(298, 1, "chapter-1.xhtml"))
        .expect("mid chapter resolves");
    adopt_initial(&mut session, 298, visible.artifact_id);
    let step = advance_past_indexing(&mut session, 298, visible.artifact_id, WHOLE_BOOK);
    let candidate = step.artifact.expect("candidate exists");
    assert!(
        !step.moves_visible_content,
        "candidate must paint the visible page: visible={:?} candidate={:?}",
        first_page_text(&session, &visible),
        first_page_text(&session, &candidate),
    );
    session
        .adopt_background_candidate(ReaderBackgroundHandoff {
            session_id: 298,
            expected_visible_artifact_id: visible.artifact_id,
            candidate_artifact_id: candidate.artifact_id,
        })
        .expect("mid-book candidate adopts");
}

/// The text of an artifact's first page, read from its page records.
fn first_page_text(session: &ReaderSession, artifact: &ReaderArtifact) -> Option<String> {
    session
        .artifact_page_records(artifact)
        .first()
        .map(|page| page.text.clone())
}
