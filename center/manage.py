import argparse
from getpass import getpass
from pydantic import ValidationError
from core.errors import Problem
from repository.directory import initialize
from service.accounts import provision


def main():
    parser = argparse.ArgumentParser(description="Relayleaf 私有账号管理")
    parser.add_argument("action", choices=("init", "reset"))
    parser.add_argument("username")
    args = parser.parse_args()
    reset = args.action == "reset"
    if (
        reset
        and input("重置将撤销此账号的全部设备及二维码。输入账号名确认 ")
        != args.username
    ):
        raise SystemExit("已取消")
    password = getpass("新密码（至少 12 位） ")
    if password != getpass("再次输入 "):
        raise SystemExit("两次输入不一致")
    initialize()
    try:
        provision(args.username, password, reset)
    except Problem as error:
        raise SystemExit(error.message) from None
    except ValidationError:
        raise SystemExit(
            "账号限 1 到 64 个英文字母、数字、点、下划线和短横线"
        ) from None
    print("账号已就绪，请在设备上登录。")


if __name__ == "__main__":
    main()
