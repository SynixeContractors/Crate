use serenity::{
    all::{CommandInteraction, CommandType, MessageId, ReactionType, UserId},
    builder::{CreateCommand, CreateMessage, EditThread},
    prelude::Context,
};
use synixe_events::{discord::db::Notification, missions::db::Response, publish, reputation};
use synixe_meta::discord::{channel::AARS, role::STAFF};
use synixe_model::missions::{
    MissionType,
    aar::{Aar, Outcome, PaymentType},
};
use synixe_proc::events_request_5;
use time::macros::offset;

pub const MENU_AAR_PAY: &str = "AAR - Pay";
pub const MENU_AAR_IDS: &str = "AAR - Get IDs";
pub const MENU_ARMA_DISCORD: &str = "Mission - Arma Discord";

use crate::discord::{
    handler::brain::voice,
    interaction::{Confirmation, Interaction},
    utils::{dm, find_members},
};

/// Tells the contractors who opted in to payday notifications what they were paid
async fn send_payday(ctx: Context, contractors: Vec<UserId>, amount: i32, mission: String) {
    let Ok(Ok((synixe_events::discord::db::Response::NotificationSubscribers(Ok(subscribers)), _))) =
        events_request_5!(
            bootstrap::NC::get().await,
            synixe_events::discord::db,
            NotificationSubscribers {
                members: contractors,
                notification: Notification::Payday,
            }
        )
        .await
    else {
        error!("failed to get payday subscribers for {mission}");
        return;
    };
    for member in subscribers {
        let balance = match events_request_5!(
            bootstrap::NC::get().await,
            synixe_events::gear::db,
            BankBalance { member }
        )
        .await
        {
            Ok(Ok((synixe_events::gear::db::Response::BankBalance(Ok(Some(balance))), _))) => {
                format!(
                    "\nYour balance is now {}",
                    bootstrap::format::money(balance, false)
                )
            }
            _ => String::new(),
        };
        dm(
            &ctx,
            member,
            format!(
                "You were paid {} for **{mission}**{balance}\n-# Turn these messages off with `/notifications`",
                bootstrap::format::money(amount, false),
            ),
        )
        .await;
    }
}

pub fn aar_ids() -> CreateCommand {
    CreateCommand::new(MENU_AAR_IDS).kind(CommandType::Message)
}

pub async fn run_aar_ids(ctx: &Context, command: &CommandInteraction) -> serenity::Result<()> {
    let mut interaction = Interaction::new(ctx, command.clone(), &[]);
    let Ok(msg) = command
        .channel_id
        .message(
            &ctx.http,
            MessageId::from(
                command
                    .data
                    .target_id
                    .expect("Should only be possible to run this command on a message"),
            ),
        )
        .await
    else {
        return interaction.reply("Failed to find message").await;
    };
    let Some(data) = msg.content.lines().find(|l| l.starts_with("Contractors: ")) else {
        return interaction.reply("Failed to find contractors list").await;
    };
    let names = data
        .trim_start_matches("Contractors: ")
        .split(", ")
        .map(std::string::ToString::to_string)
        .collect::<Vec<_>>();
    let Ok((found, unknown)) = find_members(ctx, &names).await else {
        return interaction.reply("Failed to find members").await;
    };
    if unknown.is_empty() {
        let ids = found
            .into_iter()
            .map(|id| id.1.to_string())
            .collect::<Vec<_>>();
        interaction
            .reply(format!("**IDs**\n{}", ids.join("\n")))
            .await
    } else {
        interaction
            .reply(format!(
                "Could not find the following members: {}",
                unknown.join(", ")
            ))
            .await
    }
}

pub fn aar_pay() -> CreateCommand {
    CreateCommand::new(MENU_AAR_PAY).kind(CommandType::Message)
}

#[allow(clippy::cognitive_complexity)]
#[allow(clippy::too_many_lines)]
pub async fn run_aar_pay(ctx: &Context, command: &CommandInteraction) -> serenity::Result<()> {
    let mut interaction = Interaction::new(ctx, command.clone(), &[]);
    let Some(member) = command.member.as_ref() else {
        return interaction.reply("Failed to get member").await;
    };
    if !member.roles.contains(&STAFF) {
        return interaction
            .reply("You must be staff to use this command")
            .await;
    }
    let Ok(message) = command
        .channel_id
        .message(
            &ctx.http,
            MessageId::from(
                command
                    .data
                    .target_id
                    .expect("Should only be possible to run this command on a message"),
            ),
        )
        .await
    else {
        return interaction.reply("Failed to find message").await;
    };
    let aar = match Aar::from_message(&Aar::clean_content(&message.content)) {
        Ok(aar) => aar,
        Err(e) => {
            return interaction.reply(format!(":confused: I couldn't parse that AAR. Please make sure you're using the template. Error: {e}")).await;
        }
    };
    let Ok(Ok((reputation::db::Response::CurrentReputation(Ok(Some(Some(current_rep)))), _))) =
        events_request_5!(
            bootstrap::NC::get().await,
            synixe_events::reputation::db,
            CurrentReputation {
                at: aar
                    .date()
                    .with_time(time::Time::from_hms(0, 0, 0).expect("Will always be valid date"))
                    .assume_offset(offset!(UTC)),
            }
        )
        .await
    else {
        return interaction.reply("Failed to get get reputation").await;
    };
    #[allow(clippy::cast_possible_truncation)]
    let current_rep = current_rep as f32;
    let Some(reputation) = interaction.choice(&format!("The current reputation is {current_rep:.0}. Select the reputation you want to use for this mission."), &vec![
        ("Extremely Postive", 150),
        ("Very Positive", 80),
        ("Positive", 30),
        ("Slightly Positive", 10),
        ("Neutral", 0),
        ("Slightly Negative", -10),
        ("Negative", -50),
        ("Very Negative", -100),
        ("Extremely Negative", -200),
    ].into_iter().map(
        |(name, rep)| (format!("{name} ({rep})"), rep)
    ).collect::<Vec<_>>()).await? else {
        return interaction
            .reply("Failed to get reputation")
            .await;
    };
    let Ok((ids, unknown)) = find_members(ctx, aar.contractors()).await else {
        return interaction.reply("Failed to find members").await;
    };
    if !unknown.is_empty() {
        return interaction
            .reply(format!(
                "Could not find the following members: {}",
                unknown.join(", ")
            ))
            .await;
    }
    let Ok(Ok((Response::FindScheduledDate(Ok(Some(scheduled))), _))) = events_request_5!(
        bootstrap::NC::get().await,
        synixe_events::missions::db,
        FindScheduledDate {
            mission: aar.mission().to_string(),
            date: aar.date(),
            subcon: aar.typ() == MissionType::SubContract,
        }
    )
    .await
    else {
        return interaction.reply("Failed to find scheduled date").await;
    };
    let Ok(Ok((reputation::db::Response::MissionCompleted(Ok(())), _))) = events_request_5!(
        bootstrap::NC::get().await,
        synixe_events::reputation::db,
        MissionCompleted {
            member: member.user.id,
            mission: scheduled.id.to_string(),
            reputation: reputation
                .parse()
                .expect("Should only receive the number values from the reputation choices")
        }
    )
    .await
    else {
        return interaction.reply("Failed to set reputation").await;
    };
    let Some(payment) = interaction
        .choice("Select Payment Type", &PaymentType::as_choices())
        .await?
    else {
        return interaction.reply("Failed to get payment type").await;
    };
    let Some(payment) = PaymentType::from_i32(
        payment
            .parse()
            .expect("Should only receive the number values from the payment type choices"),
    ) else {
        return interaction.reply("Failed to get payment type").await;
    };
    if interaction
        .confirm(&format!("```{}```", aar.show_math(payment, current_rep)))
        .await?
        == Confirmation::Yes
    {
        let contractors = ids.iter().map(|m| m.1).collect::<Vec<_>>();
        let contractors_paid = contractors.len();
        let contractor_amount = aar.contractor_payment(payment, current_rep);
        let group_amount = aar.employer_payment(payment, current_rep);
        if let Ok(Ok((Response::PayMission(Ok(())), _))) = events_request_5!(
            bootstrap::NC::get().await,
            synixe_events::missions::db,
            PayMission {
                scheduled: scheduled.id,
                contractors: contractors.clone(),
                contractor_amount,
                group_amount,
                outcome: *aar.outcome(),
            }
        )
        .await
        {
            // Contractors on a server get told in game
            let nats = bootstrap::NC::get().await;
            if let Err(e) = publish!(
                nats,
                synixe_events::missions::publish::Publish::Paid {
                    name: scheduled.name.clone(),
                    contractors: contractors.clone(),
                    amount: contractor_amount,
                }
            )
            .await
            {
                error!("Failed to publish mission paid: {}", e);
            }
            // Sent in the background, as there can be many and the AAR replies shouldn't wait on them
            tokio::spawn(send_payday(
                ctx.clone(),
                contractors,
                contractor_amount,
                scheduled.name.clone(),
            ));
            if let Err(e) = message
                .reply(
                    &ctx.http,
                    format!(
                        ":white_check_mark: **Paid**\n```{}```",
                        aar.show_math(payment, current_rep)
                    ),
                )
                .await
            {
                error!("Error replying to message: {}", e);
            }
            if let Some((channel, message)) = scheduled.message()
                && let Some(mut thread) = channel.message(&ctx.http, message).await?.thread
            {
                let Ok((found, unknown)) = find_members(ctx, aar.contractors()).await else {
                    return interaction.reply("Failed to find members").await;
                };
                thread
                    .send_message(&ctx.http, {
                        let mut found = found
                            .into_iter()
                            .map(|id| format!("<@{}>", id.1))
                            .collect::<Vec<String>>();
                        found.extend(unknown);
                        CreateMessage::default().content(format!(
                            "Contractors Paid: {}\n```{}```",
                            found.join(", "),
                            aar.show_math(payment, current_rep)
                        ))
                    })
                    .await?;
                // Before the thread is locked
                if let Some(line) = voice::react(&format!(
                    "The mission \"{}\" was just paid out. It was {}. {} contractors were paid {} each, and the company was paid {}.",
                    scheduled.name,
                    match aar.outcome() {
                        Outcome::Success => "a success",
                        Outcome::Partial => "a partial success",
                        Outcome::Failure => "a failure",
                    },
                    contractors_paid,
                    bootstrap::format::money(contractor_amount, false),
                    bootstrap::format::money(group_amount, false),
                ))
                .await
                    && let Err(e) = thread.say(&ctx.http, line).await
                {
                    error!("Error posting brodsky's payout reaction: {}", e);
                }
                thread
                    .edit_thread(&ctx.http, EditThread::default().locked(true).archived(true))
                    .await?;
            }
            AARS.say(
                &ctx,
                format!(
                    "```ansi{}{}\n\n{}```",
                    if aar.content().starts_with('\n') {
                        ""
                    } else {
                        "\n"
                    },
                    aar.content(),
                    aar.show_math(payment, current_rep)
                ),
            )
            .await?;
            interaction.reply("Mission Paid").await?;
            if let Err(e) = message
                .react(&ctx.http, ReactionType::Unicode("✅".to_string()))
                .await
            {
                error!("Error reacting to message: {}", e);
            }
        } else {
            interaction.reply("Failed to pay mission").await?;
        }
    }
    Ok(())
}

pub fn arma_discord() -> CreateCommand {
    CreateCommand::new(MENU_ARMA_DISCORD).kind(CommandType::Message)
}

pub async fn run_arma_discord(ctx: &Context, command: &CommandInteraction) -> serenity::Result<()> {
    let mut interaction = Interaction::new(ctx, command.clone(), &[]);
    let Ok(Ok((Response::FetchScheduledMessage(Ok(Some(scheduled))), _))) = events_request_5!(
        bootstrap::NC::get().await,
        synixe_events::missions::db,
        FetchScheduledMessage {
            channel: command.channel_id,
            message: MessageId::from(
                command
                    .data
                    .target_id
                    .expect("Should only be possible to run this command on a message")
            )
        }
    )
    .await
    else {
        error!("Failed to fetch scheduled mission for component");
        return Ok(());
    };

    let title = scheduled.name;
    let summary = scheduled.summary;
    let time = format!("<t:{}:F>", scheduled.start.unix_timestamp());

    let text = format!(
        "```
## {title}

Group: **Synixe Contractors**
Branch: **Semi Realism**
Main Language: English
Operation Time: {time}
Operation Type: Assault
Required Mods: ACE, ACRE, Aegis

{summary}

Discord: https://discord.com/invite/SZhzv6z
```"
    );
    interaction.reply(text).await?;
    Ok(())
}
