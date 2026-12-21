//! Turns [`SyncAction`]s into `iced::Task`s and their results into [`SyncEvent`]s.
//! No state of its own: `SyncState` decides, this only does the IO.

use std::sync::Arc;

use dayflow_caldav::{CalDavClient, Discovery, Error, FetchResult, SyncAction, TimeRange};
use dayflow_core::Calendar;
use iced::Task;
use url::Url;

#[derive(Debug, Clone)]
pub enum SyncEvent {
    Discovered {
        generation: u64,
        result: Result<Arc<Discovery>, Error>,
    },
    Calendars {
        generation: u64,
        result: Result<Vec<Calendar>, Error>,
    },
    Events {
        generation: u64,
        calendar: Url,
        range: TimeRange,
        result: Result<Arc<FetchResult>, Error>,
    },
}

/// One task per action, each on its own clone of the (cheap) client.
pub fn run<M: Send + 'static>(
    actions: Vec<SyncAction>,
    client: &CalDavClient,
    wrap: fn(SyncEvent) -> M,
) -> Task<M> {
    Task::batch(actions.into_iter().map(|action| {
        let client = client.clone();
        match action {
            SyncAction::Discover { generation } => Task::perform(
                async move { client.discover().await.map(Arc::new) },
                move |result| wrap(SyncEvent::Discovered { generation, result }),
            ),
            SyncAction::ListCalendars { generation, home } => Task::perform(
                async move { client.list_calendars(&home).await },
                move |result| wrap(SyncEvent::Calendars { generation, result }),
            ),
            SyncAction::Fetch {
                calendar,
                range,
                generation,
                components,
            } => {
                let url = calendar.clone();
                Task::perform(
                    async move {
                        client
                            .fetch_calendar(&url, range, components)
                            .await
                            .map(Arc::new)
                    },
                    move |result| {
                        wrap(SyncEvent::Events {
                            generation,
                            calendar: calendar.clone(),
                            range,
                            result,
                        })
                    },
                )
            }
        }
    }))
}
