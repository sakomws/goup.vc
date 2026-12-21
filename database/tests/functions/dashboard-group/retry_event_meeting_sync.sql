begin;
select plan(8);

\set communityID 'e1000000-0000-0000-0000-000000000001'
\set eventCategoryID 'e1000000-0000-0000-0000-000000000002'
\set groupCategoryID 'e1000000-0000-0000-0000-000000000003'
\set groupID 'e1000000-0000-0000-0000-000000000004'
\set eventID 'e1000000-0000-0000-0000-000000000005'
\set sessionID 'e1000000-0000-0000-0000-000000000006'
\set pendingEventID 'e1000000-0000-0000-0000-000000000007'
\set startedEventID 'e1000000-0000-0000-0000-000000000008'
\set unpublishedEventID 'e1000000-0000-0000-0000-000000000009'
\set manualEventID 'e1000000-0000-0000-0000-000000000010'

select fx_community(:'communityID');
select fx_group_category(:'groupCategoryID', :'communityID');
select fx_event_category(:'eventCategoryID', :'communityID');
select fx_group(:'groupID', :'communityID', :'groupCategoryID');

select fx_event(:'eventID', :'groupID', :'eventCategoryID', jsonb_build_object(
    'ends_at', current_timestamp + interval '2 days 2 hours',
    'event_kind_id', 'virtual',
    'meeting_error', 'safe provider error',
    'meeting_in_sync', true,
    'meeting_provider_id', 'zoom',
    'meeting_requested', true,
    'published', true,
    'starts_at', current_timestamp + interval '2 days'
));
select fx_event(:'pendingEventID', :'groupID', :'eventCategoryID', jsonb_build_object(
    'ends_at', current_timestamp + interval '2 days 2 hours',
    'event_kind_id', 'virtual',
    'meeting_error', 'old error',
    'meeting_in_sync', false,
    'meeting_provider_id', 'zoom',
    'meeting_requested', true,
    'published', true,
    'starts_at', current_timestamp + interval '2 days'
));
select fx_event(:'startedEventID', :'groupID', :'eventCategoryID', jsonb_build_object(
    'ends_at', current_timestamp + interval '1 hour',
    'event_kind_id', 'virtual',
    'meeting_error', 'safe provider error',
    'meeting_in_sync', true,
    'meeting_provider_id', 'zoom',
    'meeting_requested', true,
    'published', true,
    'starts_at', current_timestamp - interval '1 hour'
));
select fx_event(:'unpublishedEventID', :'groupID', :'eventCategoryID', jsonb_build_object(
    'ends_at', current_timestamp + interval '2 days 2 hours',
    'event_kind_id', 'virtual',
    'meeting_error', 'safe provider error',
    'meeting_in_sync', true,
    'meeting_provider_id', 'zoom',
    'meeting_requested', true,
    'published', false,
    'starts_at', current_timestamp + interval '2 days'
));
select fx_event(:'manualEventID', :'groupID', :'eventCategoryID', jsonb_build_object(
    'ends_at', current_timestamp + interval '2 days 2 hours',
    'event_kind_id', 'virtual',
    'meeting_requested', false,
    'published', true,
    'starts_at', current_timestamp + interval '2 days'
));

insert into session (
    session_id, event_id, name, session_kind_id, starts_at, ends_at,
    meeting_error, meeting_in_sync, meeting_provider_id, meeting_requested
) values (
    :'sessionID', :'eventID', 'Failed Session', 'virtual',
    current_timestamp + interval '1 day', current_timestamp + interval '1 day 1 hour',
    'safe provider error', true, 'zoom', true
);

select lives_ok(
    format($$select retry_event_meeting_sync(%L::uuid, %L::uuid)$$, :'groupID', :'eventID'),
    'requeues a failed event meeting'
);
select results_eq(
    format($$select meeting_error, meeting_in_sync from event where event_id = %L::uuid$$, :'eventID'),
    $$values (null::text, false)$$,
    'clears the event error and marks it pending'
);
select lives_ok(
    format(
        $$select retry_event_meeting_sync(%L::uuid, %L::uuid, %L::uuid)$$,
        :'groupID', :'eventID', :'sessionID'
    ),
    'requeues a failed session meeting'
);
select results_eq(
    format($$select meeting_error, meeting_in_sync from session where session_id = %L::uuid$$, :'sessionID'),
    $$values (null::text, false)$$,
    'clears the session error and marks it pending'
);
select throws_ok(
    format($$select retry_event_meeting_sync(%L::uuid, %L::uuid)$$, :'groupID', :'pendingEventID'),
    'meeting sync is already pending',
    'rejects a duplicate pending retry'
);
select throws_ok(
    format($$select retry_event_meeting_sync(%L::uuid, %L::uuid)$$, :'groupID', :'startedEventID'),
    'meeting sync cannot be retried after the event has started',
    'rejects retries after the event starts'
);
select throws_ok(
    format($$select retry_event_meeting_sync(%L::uuid, %L::uuid)$$, :'groupID', :'unpublishedEventID'),
    'event must be published to retry meeting sync',
    'rejects retries for unpublished events'
);
select throws_ok(
    format($$select retry_event_meeting_sync(%L::uuid, %L::uuid)$$, :'groupID', :'manualEventID'),
    'automatic meeting is not requested for this event',
    'rejects retries for manual meetings'
);

select * from finish();
rollback;
