import { OhosViewContent } from './Host'
@Component
export struct SdkView {
  content!: OhosViewContent;
  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      this.content.builder.builder(this.content.args)
    }.width('100%').height('100%')
  }
}
