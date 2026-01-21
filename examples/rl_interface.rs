//! Example demonstrating the Gym-like RL interface
//!
//! This example shows how to use rust_go's reinforcement learning interface,
//! which mirrors Game's Python Gym environment.
//!
//! Run with: cargo run --example rl_interface

use rust_go::env::{create_env, EnvPreset, Environment, MultiAgentEnvironment};
use rust_go::Action;
use std::collections::HashMap;

fn main() {
    println!("=== Game RL Interface Demo ===\n");

    let mut env = create_env(EnvPreset::StT2P2);

    env.seed(42);

    let obs = env.reset();

    println!("Environment Info:");
    println!("  Teams: {}", env.num_teams());
    println!("  Agents: {}", env.num_agents());
    println!("  Agent IDs: {:?}", env.agent_ids());
    println!();

    println!("Team Infos:");
    for team_info in env.get_team_infos() {
        println!(
            "  Team {}: score={:.1}, players={:?}",
            team_info.team_id,
            team_info.score,
            team_info.player_ids.len()
        );
    }
    println!();

    println!("Initial Observation:");
    println!("  Frame: {}", obs.global.frame_count);
    println!("  Remaining frames: {}", obs.global.remaining_frames);
    println!("  Leaderboard: {:?}", obs.global.leaderboard);
    println!();

    println!("Running game loop for 100 steps...\n");

    for step in 0..100 {
        let mut actions = HashMap::new();

        for (i, player_id) in env.agent_ids().iter().enumerate() {
            let angle = (step as f32 * 0.1 + i as f32 * 0.5).sin();
            let dx = angle.cos();
            let dy = angle.sin();

            let action = if step % 50 == 25 {
                Action::split(dx, dy)
            } else if step % 30 == 15 {
                Action::eject(dx, dy)
            } else {
                Action::move_only(dx, dy)
            };

            actions.insert(*player_id, action);
        }

        let result = env.step(&actions);

        if step % 20 == 0 || result.done {
            println!("Step {}:", step);
            println!("  Reward: {:.2}", result.reward);
            println!("  Done: {}", result.done);

            let rewards = env.get_player_rewards();
            println!(
                "  Per-player rewards: {:?}",
                rewards
                    .iter()
                    .map(|(_, r)| format!("{:.1}", r))
                    .collect::<Vec<_>>()
            );

            println!(
                "  Leaderboard: {:?}",
                result
                    .observation
                    .global
                    .leaderboard
                    .iter()
                    .map(|(tid, score)| format!("T{}:{:.0}", tid, score))
                    .collect::<Vec<_>>()
            );
            println!();
        }

        if result.done {
            println!("Game Over!");
            break;
        }
    }

    let final_infos = env.get_team_infos();
    println!("\n=== Final Results ===");
    for team in final_infos {
        println!("Team {}: {:.1} points", team.team_id, team.score);
    }

    env.close();
    println!("\nEnvironment closed.");
}
