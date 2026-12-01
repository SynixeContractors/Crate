//! Scheduling and running missions.

#![allow(clippy::use_self)]

/// Interact with the database.
pub mod db {
    use std::collections::HashMap;

    use serenity::model::prelude::{ChannelId, MessageId, UserId};
    use synixe_model::missions::{Mission, MissionRsvp, Rsvp, ScheduledMission};
    use synixe_proc::events_requests;
    use time::{Date, OffsetDateTime};
    use uuid::Uuid;

    /// A mission a member was paid for
    #[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
    pub struct MemberMission {
        pub scheduled: Uuid,
        pub name: String,
        pub typ: synixe_model::missions::MissionType,
        pub start: OffsetDateTime,
        pub payout: i32,
    }

    events_requests!(db.missions {
        /// The missions a member has been paid for, newest first
        struct MemberMissions {
            member: UserId,
        } => (Result<Vec<MemberMission>, String>)
        /// The member leading a scheduled mission, if one has claimed it
        struct FetchOperationLead {
            scheduled: Uuid,
        } => (Result<Option<UserId>, String>)
        /// Claim a scheduled mission's lead if no one has. Responds with whoever leads it afterwards.
        struct ClaimOperationLead {
            scheduled: Uuid,
            member: UserId,
        } => (Result<Option<UserId>, String>)
        /// Set or clear a scheduled mission's lead whoever holds it, for staff
        struct SetOperationLead {
            scheduled: Uuid,
            member: Option<UserId>,
        } => (Result<(), String>)
        /// Give up a scheduled mission's lead, if `member` holds it
        struct ReleaseOperationLead {
            scheduled: Uuid,
            member: UserId,
        } => (Result<(), String>)
        /// Schedule a mission
        struct Schedule {
            /// The mission to schedule.
            mission: String,
            /// The day to schedule the mission.
            date: OffsetDateTime,
        } => (Result<Option<ScheduledMission>, String>)
        /// Checks if a day is already scheduled.
        struct IsScheduled {
            /// The day to check.
            date: OffsetDateTime,
        } => (Result<Option<Option<bool>>, String>)
        /// Remove a scheduled mission.
        struct Unschedule {
            /// The mission to remove.
            scheduled: Uuid,
        } => (Result<(), String>)
        /// Set the message for a scheduled mission.
        struct SetScheduledMesssage {
            /// The scheduled mission to update.
            scheduled: Uuid,
            /// Channel id
            channel: ChannelId,
            /// The message in #schedule
            message: MessageId,
        } => (Result<(), String>)
        /// Fetch a single scheduled mission by it's message id
        struct FetchScheduledMessage {
            /// Channel id to fetch from.
            channel: ChannelId,
            /// The message id to fetch.
            message: MessageId,
        } => (Result<Option<ScheduledMission>, String>)
        /// Set the AAR message for a scheduled mission.
        struct SetScheduledAar {
            /// The scheduled mission to update.
            scheduled: Uuid,
            /// The message in #aar
            message: MessageId,
        } => (Result<(), String>)
        /// Fetch a single scheduled mission by it's AAR message id
        struct FetchScheduledAar {
            /// The message id to fetch.
            message: MessageId,
        } => (Result<Option<ScheduledMission>, String>)
        /// Gets all upcoming missions.
        struct UpcomingSchedule {} => (Result<Vec<ScheduledMission>, String>)
        /// Find a scheduled mission by date
        struct FindScheduledDate {
            /// The mission name
            mission: String,
            /// The date to find.
            date: Date,
            /// Was a subcon
            subcon: bool,
        } => (Result<Option<ScheduledMission>, String>)
        /// Members to remind that a mission is starting: those who RSVP'd yes and opted in to mission
        /// reminders, who aren't connected to the mission's server
        struct MissionReminderRecipients {
            /// The scheduled mission
            scheduled: Uuid,
            /// The server the mission runs on, or `None` to count a connection to any server
            server: Option<String>,
        } => (Result<Vec<UserId>, String>)
        /// Pays the group and contractors for a mission.
        struct PayMission {
            /// The mission to pay.
            scheduled: Uuid,
            /// The contractors to pay.
            contractors: Vec<UserId>,
            /// The amount to pay contractors
            contractor_amount: i32,
            /// The amount to pay the group
            group_amount: i32,
            /// How the mission went, from its AAR
            outcome: synixe_model::missions::aar::Outcome,
        } => (Result<(), String>)

        /// Update missions from the GitHub list
        struct UpdateMissionList {} => (Result<(), String>)
        /// Fetch the list of missions
        struct FetchMissionList {
            /// Filter the list of missions by name
            search: Option<String>,
        } => (Result<Vec<Mission>, String>)
        /// Fetch a single mission
        struct FetchMission {
            /// The mission to fetch.
            mission: String,
        } => (Result<Option<Mission>, String>)

        /// Fetch the RSVPs for a mission
        struct FetchMissionRsvps {
            /// The mission to fetch.
            scheduled: Uuid,
        } => (Result<Vec<MissionRsvp>, String>)
        /// Add an RSVP to a mission
        struct AddMissionRsvp {
            /// The mission to RSVP to.
            scheduled: Uuid,
            /// The user to RSVP.
            member: String,
            /// Their RSVP.
            rsvp: Rsvp,
            /// Extra details
            details: Option<String>,
        } => (Result<(), String>)

        /// Fetch the current mission
        struct FetchCurrentMission {} => (Result<Option<ScheduledMission>, String>)

        /// Fetch upcoming missions in a specific channel
        struct FetchUpcomingChannel {
            /// The channel to fetch.
            channel: ChannelId,
        } => (Result<Vec<ScheduledMission>, String>)

        /// Fetch the counts of missions attended for members
        struct FetchMissionCounts {
            /// The members to fetch.
            members: Vec<UserId>,
        } => (Result<HashMap<UserId, i32>, String>)
    });
}

/// Interact with executor
pub mod executions {
    use synixe_proc::events_requests;

    events_requests!(executor.missions {
        /// Post about upcoming missions
        struct PostUpcomingMissions {} => (Result<(), String>)
    });
}

/// Inform services about missions.
pub mod publish {
    use serenity::model::prelude::UserId;
    use synixe_model::missions::{MissionType, ScheduledMission};
    use synixe_proc::events_publish;

    events_publish!(publish.missions {
        /// Publish a scheduled mission
        /// This event can be fired at any 5 minute inverval, but is not guaranteed
        struct StartingSoon {
            /// The schedule mission
            scheduled: ScheduledMission,
            /// Minutes until the mission starts
            minutes: i64,
        }
        /// It's time to load a mission on a server
        struct ChangeMission {
            /// The mission to load
            id: String,
            /// Type of mission
            mission_type: MissionType,
            /// Reason for the mission change
            reason: String,
        }
        /// Warn that the mission is about to change
        struct WarnChangeMission {
            /// The mission to load
            id: String,
            /// Type of mission
            mission_type: MissionType,
        }
        /// A mission's AAR was paid
        struct Paid {
            /// The mission's name
            name: String,
            /// The contractors that were paid
            contractors: Vec<UserId>,
            /// What each contractor was paid
            amount: i32,
        }
    });
}
