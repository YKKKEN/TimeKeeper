import React from "react";

interface ErrorBoundaryState {
  hasError: boolean;
}

export class ErrorBoundary extends React.Component<
  React.PropsWithChildren,
  ErrorBoundaryState
> {
  state: ErrorBoundaryState = { hasError: false };

  static getDerivedStateFromError(): ErrorBoundaryState {
    return { hasError: true };
  }

  componentDidCatch(error: unknown) {
    console.error("TimeKeeper UI error", error);
  }

  render() {
    if (this.state.hasError) {
      return (
        <div className="flex min-h-screen items-center justify-center bg-background px-6 text-foreground">
          <div className="max-w-sm rounded-lg border border-border bg-card p-5 shadow-sm">
            <h1 className="text-base font-semibold">设置面板暂时不可用</h1>
            <p className="mt-2 text-sm text-muted-foreground">
              请从托盘退出后重新打开 TimeKeeper。
            </p>
          </div>
        </div>
      );
    }

    return this.props.children;
  }
}
