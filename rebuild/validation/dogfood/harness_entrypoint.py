"""Argument handling for the local Dogfood evaluator."""
import argparse

def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    subparsers = parser.add_subparsers(dest="command", required=True)
    subparsers.add_parser("self-test")
    blocker = subparsers.add_parser("inspect-work")
    blocker.add_argument("--candidate-head", required=True)
    blocker.add_argument("--descriptor", required=True)
    blocker.add_argument("--repository", required=True)
    blocker.add_argument("--work-capture", required=True)
    blocker.add_argument("--output", required=True)
    return parser.parse_args()


def main(inspect_work, self_test) -> int:
    args = parse_args()
    if args.command == "self-test":
        return self_test()
    if args.command == "inspect-work":
        return inspect_work(args)
    raise ValueError("unknown Dogfood operation")
